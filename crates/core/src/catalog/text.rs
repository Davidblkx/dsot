//! Compares names the way people do.

use std::collections::HashSet;

/// Lowercase words without diacritics and punctuation, separated by one space.
/// Names made only of punctuation are kept.
pub(crate) fn normalize(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            '&' => plain.push_str(" and "),
            '\'' | '’' | '‘' | '`' => {} // "don't" is one word
            '\u{300}'..='\u{36f}' => {}  // combining marks
            c if c.is_alphanumeric() => match fold(c) {
                Some(ascii) => plain.push_str(ascii),
                None => plain.push(c),
            },
            _ => plain.push(' '),
        }
    }
    let words: Vec<_> = plain.split_whitespace().collect();
    if words.is_empty() {
        return text.trim().to_lowercase();
    }
    words.join(" ")
}

/// A date as far as it is known: catalogs fill unknown parts with zeros.
pub(super) fn known_date(date: &str) -> Option<String> {
    let known = date.trim().split('-').map(str::trim);
    let known: Vec<_> = known
        .take_while(|part| part.parse().is_ok_and(|n: u32| n > 0))
        .collect();
    (!known.is_empty()).then(|| known.join("-"))
}

/// The year of a date such as `1959-08-17`.
pub(crate) fn year_of(date: &str) -> Option<i32> {
    let year = date.trim().split('-').next()?;
    year.parse()
        .ok()
        .filter(|year| (1000..=9999).contains(year))
}

/// A title without what editions add to it, such as `(Deluxe Edition)` or
/// ` - Remastered 2009`.
pub(crate) fn plain_title(title: &str) -> &str {
    let mut plain = title.trim();
    loop {
        let open = match plain.chars().last() {
            Some(')') => plain.rfind('('),
            Some(']') => plain.rfind('['),
            _ => plain.rfind(" - ").filter(|at| names_edition(&plain[*at..])),
        };
        match open.map(|open| plain[..open].trim_end()) {
            Some(rest) if !rest.is_empty() => plain = rest,
            _ => return plain,
        }
    }
}

/// Whether something added to a title is about the edition, and not part of
/// the name like the movement of a sonata.
pub(crate) fn names_edition(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "bonus",
        "deluxe",
        "demo",
        "edition",
        "ep",
        "live",
        "mix",
        "mono",
        "remaster",
        "remastered",
        "single",
        "stereo",
        "take",
        "version",
    ];
    normalize(text).split(' ').any(|word| WORDS.contains(&word))
}

/// `None` for text that says nothing.
pub(super) fn present(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.trim().is_empty())
}

/// Names that are not the main one, each of them once.
pub(super) fn other_names(main: &str, names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::from([String::new(), main.trim().to_lowercase()]);
    let names = names.into_iter().map(|name| name.trim().to_string());
    names
        .filter(|name| seen.insert(name.to_lowercase()))
        .collect()
}

/// The base letters of a lowercase Latin letter with a diacritic.
fn fold(c: char) -> Option<&'static str> {
    Some(match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' | 'ạ' | 'ả' | 'ấ' | 'ầ' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ď' | 'đ' | 'ð' => "d",
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | 'ẹ' | 'ế' | 'ề' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | 'ǐ' => "i",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'ơ' | 'ǒ' | 'ộ' | 'ố' => "o",
        'œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
        'ß' => "ss",
        'ţ' | 'ť' | 'ŧ' | 'ț' => "t",
        'þ' => "th",
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ư' | 'ǔ' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => return None,
    })
}

/// How alike two names are, from 0 to 1, by the edits between them.
pub(crate) fn similarity(a: &str, b: &str) -> f32 {
    let (a, b) = (normalize(a), normalize(b));
    let (a, b): (Vec<_>, Vec<_>) = (a.chars().collect(), b.chars().collect());
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 1.0;
    }
    1.0 - ratio(levenshtein(&a, &b), longest)
}

/// Names are short enough that this is exact.
pub(crate) fn ratio(part: usize, whole: usize) -> f32 {
    let float = |n: usize| f32::from(u16::try_from(n).unwrap_or(u16::MAX));
    float(part) / float(whole.max(1))
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, left) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, right) in b.iter().enumerate() {
            let replaced = diagonal + usize::from(left != right);
            diagonal = row[j + 1];
            row[j + 1] = replaced.min(diagonal + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spelling_variants_are_equal() {
        for (a, b) in [
            ("Sigur Rós", "sigur ros"),
            ("Ágætis byrjun", "Agaetis  Byrjun"),
            ("Don’t Give Up!", "Dont give up"),
            ("Simon & Garfunkel", "Simon and Garfunkel"),
            ("AC/DC", "ac dc"),
            ("e\u{301}te\u{301}", "été"),
        ] {
            assert_eq!(normalize(a), normalize(b));
        }
        assert_eq!(normalize(" ( ) "), "( )");
        assert_eq!(normalize("東京 事変"), "東京 事変");
    }

    #[test]
    fn unknown_parts_of_dates_are_dropped() {
        for (date, known) in [
            ("2002-09-24", Some("2002-09-24")),
            ("2002-09-00", Some("2002-09")),
            ("1979", Some("1979")),
            ("0000-00-00", None),
            ("", None),
            ("Unknown", None),
        ] {
            assert_eq!(known_date(date).as_deref(), known);
        }
    }

    #[test]
    fn years_are_taken_from_dates() {
        for (date, year) in [
            ("1959-08-17", Some(1959)),
            ("1959", Some(1959)),
            ("0000", None),
            ("", None),
            ("Unknown", None),
        ] {
            assert_eq!(year_of(date), year, "{date}");
        }
    }

    #[test]
    fn titles_lose_what_editions_add() {
        for (title, plain) in [
            ("So What (Live) [2009 Remaster]", "So What"),
            ("So What - Remastered", "So What"),
            ("(Nice Dream)", "(Nice Dream)"),
            ("Jay-Z", "Jay-Z"),
            ("Sonata No. 14 - I. Adagio", "Sonata No. 14 - I. Adagio"),
            ("So What", "So What"),
        ] {
            assert_eq!(plain_title(title), plain);
        }
    }

    #[test]
    fn other_names_are_listed_once() {
        let names = ["low", "LOW (band)", " ", "Low (Band)", "Löw"].map(String::from);
        assert_eq!(other_names("Low", names), ["LOW (band)", "Löw"]);
    }

    #[test]
    fn similarity_reflects_the_number_of_edits() {
        let chars = |text: &str| text.chars().collect::<Vec<_>>();
        assert_eq!(levenshtein(&chars("kitten"), &chars("sitting")), 3);
        assert_eq!(levenshtein(&chars(""), &chars("abc")), 3);
        assert_eq!(similarity("Trust", "TRUST"), 1.0);
        assert_eq!(similarity("", ""), 1.0);
        assert_eq!(similarity("abc", ""), 0.0);
        assert_eq!(similarity("abcd", "abcx"), 0.75);
    }
}
