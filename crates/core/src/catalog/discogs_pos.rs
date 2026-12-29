//! Track positions and durations as Discogs writes them.

use std::collections::{HashMap, HashSet};

/// What a position says about the medium of a track.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Medium {
    /// Nothing: `1`, `02`
    Unnamed,
    /// `CD2-03`, `2.04` or `DVD-1`: a possibly empty word and a number.
    Disc { word: String, number: Option<u32> },
    /// `A1` or `B`: the first or second side of a record or cassette, `C` and
    /// `D` those of the next one.
    Side(u32),
}

impl Medium {
    /// Numbers of media are only comparable within a family.
    fn family(&self) -> &str {
        match self {
            Self::Unnamed => "",
            Self::Disc { word, .. } => word,
            Self::Side(_) => "side",
        }
    }

    fn number(&self) -> u32 {
        match self {
            Self::Unnamed => 1,
            Self::Disc { number, .. } => number.unwrap_or(1),
            Self::Side(side) => side / 2 + 1,
        }
    }
}

/// `None` if nothing can be told from the position.
fn parse(position: &str) -> Option<(Medium, Option<u32>)> {
    let position = position.trim().to_ascii_uppercase();
    if let Some((medium, track)) = position.rsplit_once(['-', '.']) {
        let track = track.trim().parse().ok()?;
        let (word, number) = split_number(medium.trim())?;
        let medium = match side(word) {
            Some(side) if number.is_none() => Medium::Side(side),
            _ => Medium::Disc {
                word: word.to_string(),
                number,
            },
        };
        return Some((medium, Some(track)));
    }
    let (word, number) = split_number(&position)?;
    if word.is_empty() {
        return Some((Medium::Unnamed, Some(number?)));
    }
    let medium = side(word).map_or_else(
        || Medium::Disc {
            word: word.to_string(),
            number: None,
        },
        Medium::Side,
    );
    Some((medium, number))
}

/// `CD12` → `CD` and 12
fn split_number(text: &str) -> Option<(&str, Option<u32>)> {
    let word = text.trim_end_matches(|c: char| c.is_ascii_digit());
    if !word.chars().all(|c| c.is_alphabetic() || c == ' ') {
        return None;
    }
    let number = &text[word.len()..];
    let number = match number {
        "" => None,
        digits => Some(digits.parse().ok()?),
    };
    Some((word.trim(), number))
}

/// The index of a side. `AA` is the back of a record with two main sides.
fn side(word: &str) -> Option<u32> {
    match word.as_bytes() {
        [letter @ b'A'..=b'Z'] => Some(u32::from(letter - b'A')),
        b"AA" => Some(1),
        _ => None,
    }
}

/// Disc and track number for the positions of a track list. No two are equal.
///
/// Tracks of a record are counted across its sides. Media of different kinds,
/// such as a CD with a DVD, get disc numbers in the order they appear in.
pub(super) fn places<'a>(positions: impl IntoIterator<Item = &'a str>) -> Vec<(u32, u32)> {
    let mut parsed: Vec<(Medium, Option<u32>)> = Vec::new();
    for position in positions {
        let unknown = || {
            let previous = parsed.last().map(|(medium, _)| medium.clone());
            (previous.unwrap_or(Medium::Unnamed), None)
        };
        let next = parse(position).unwrap_or_else(unknown);
        parsed.push(next);
    }
    let families: HashSet<_> = parsed.iter().map(|(medium, _)| medium.family()).collect();
    let mut discs: Vec<(&str, u32)> = Vec::new();
    let mut last: HashMap<u32, u32> = HashMap::new();
    let mut used: HashSet<(u32, u32)> = HashSet::new();
    let mut places = Vec::with_capacity(parsed.len());
    for (medium, track) in &parsed {
        let mut disc = medium.number().max(1);
        if families.len() > 1 {
            let key = (medium.family(), disc);
            let index = discs.iter().position(|known| *known == key);
            let index = index.unwrap_or_else(|| {
                discs.push(key);
                discs.len() - 1
            });
            disc = u32::try_from(index).unwrap_or(u32::MAX - 1) + 1;
        }
        let last = last.entry(disc).or_default();
        let is_counted = !matches!(medium, Medium::Disc { .. });
        let track = track
            .filter(|track| !is_counted && *track > 0 && !used.contains(&(disc, *track)))
            .unwrap_or(*last + 1);
        *last = track.max(*last);
        used.insert((disc, track));
        places.push((disc, track));
    }
    places
}

/// The track that a part such as `6a` or `6.1` belongs to.
pub(super) fn whole_track(position: &str) -> Option<&str> {
    let position = position.trim();
    let whole = position.trim_end_matches(|c: char| c.is_ascii_lowercase());
    if whole != position {
        return Some(whole).filter(|whole| !whole.is_empty());
    }
    let (whole, part) = position.rsplit_once('.')?;
    // `2.04` is a track of the second disc.
    (!part.starts_with('0')).then_some(whole)
}

/// `3:45` or `1:02:03` in milliseconds.
pub(super) fn duration_ms(duration: &str) -> Option<u64> {
    let parts = duration.trim().split(':').map(|part| {
        let is_number = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        part.parse().ok().filter(|_| is_number)
    });
    let parts: Option<Vec<u64>> = parts.collect();
    let seconds = match parts?.as_slice() {
        [minutes, seconds] => minutes.checked_mul(60)?.checked_add(*seconds)?,
        [hours, minutes, seconds] => hours
            .checked_mul(60)?
            .checked_add(*minutes)?
            .checked_mul(60)?
            .checked_add(*seconds)?,
        _ => return None,
    };
    seconds.checked_mul(1000).filter(|ms| *ms > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn check(positions: &[&str], expected: &[(u32, u32)]) {
        assert_eq!(places(positions.iter().copied()), expected, "{positions:?}");
    }

    #[test]
    fn records_are_counted_across_sides() {
        check(&["A1", "A2", "B1", "B2"], &[(1, 1), (1, 2), (1, 3), (1, 4)]);
        check(
            &["A1", "B1", "C1", "D1", "D2", "E1"],
            &[(1, 1), (1, 2), (2, 1), (2, 2), (2, 3), (3, 1)],
        );
        check(&["A", "B"], &[(1, 1), (1, 2)]);
        check(&["A1", "AA1"], &[(1, 1), (1, 2)]);
        check(&["A-1", "B-1"], &[(1, 1), (1, 2)]);
        check(&["a1", "b1"], &[(1, 1), (1, 2)]);
    }

    #[test]
    fn discs_can_have_prefixes() {
        check(&["CD1-1", "CD1-2", "CD2-1"], &[(1, 1), (1, 2), (2, 1)]);
        check(&["1-01", "1-02", "2-01"], &[(1, 1), (1, 2), (2, 1)]);
        check(&["CD2-03", "CD2-04"], &[(2, 3), (2, 4)]);
        check(&["1.01", "2.04"], &[(1, 1), (2, 4)]);
        check(&["CD-1", "CD-2"], &[(1, 1), (1, 2)]);
    }

    #[test]
    fn different_media_do_not_collide() {
        check(
            &["1", "2", "DVD-1", "DVD-2"],
            &[(1, 1), (1, 2), (2, 1), (2, 2)],
        );
        check(&["CD1-1", "CD2-1", "DVD1-1"], &[(1, 1), (2, 1), (3, 1)]);
        check(
            &["A1", "B1", "CD1", "CD2"],
            &[(1, 1), (1, 2), (2, 1), (2, 2)],
        );
        check(&["1-1", "1-1"], &[(1, 1), (1, 2)]);
    }

    #[test]
    fn plain_and_missing_positions_are_sequential() {
        check(&["1", "02", "3"], &[(1, 1), (1, 2), (1, 3)]);
        check(&["", "", "?"], &[(1, 1), (1, 2), (1, 3)]);
        check(&["CD2-1", ""], &[(2, 1), (2, 2)]);
        check(&["0", "99999999999", "-"], &[(1, 1), (1, 2), (1, 3)]);
        check(&[], &[]);
    }

    #[test]
    fn parts_belong_to_a_track() {
        for (part, whole) in [
            ("6a", Some("6")),
            ("A1b", Some("A1")),
            ("6.1", Some("6")),
            ("6", None),
            ("2-1", None),
            ("2.04", None),
            ("a", None),
        ] {
            assert_eq!(whole_track(part), whole);
        }
    }

    #[test]
    fn durations_are_minutes_or_hours() {
        for (text, ms) in [
            ("3:45", Some(225_000)),
            ("03:05", Some(185_000)),
            ("1:02:03", Some(3_723_000)),
            ("", None),
            ("0:00", None),
            ("45", None),
            ("3:4x", None),
            ("1:2:3:4", None),
            ("99999999999999999999:00", None),
            ("9999999999999999999:00", None),
        ] {
            assert_eq!(duration_ms(text), ms, "{text}");
        }
    }
}
