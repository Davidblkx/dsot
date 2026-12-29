//! Paths of the files DSOT adds to a managed volume, rendered from tags.

/// Longest rendered field in bytes. File systems allow 255 per path segment.
const MAX_FIELD_BYTES: usize = 180;

const FIELDS: &[&str] = &[
    "artist",
    "album_artist",
    "album",
    "year",
    "disc",
    "disc_prefix",
    "track",
    "title",
    "ext",
];

/// Values available to a layout template.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayoutFields {
    pub artist: Option<String>,
    pub album_artist: Option<String>,
    pub album: Option<String>,
    /// As in the catalog, starting with the year.
    pub release_date: Option<String>,
    pub disc: u32,
    /// Discs of the release, or 0 if unknown.
    pub disc_count: u32,
    pub track: u32,
    pub title: Option<String>,
    pub ext: String,
}

enum Part<'a> {
    Literal(&'a str),
    Field { name: &'a str, width: usize },
}

/// Check a template such as `{artist}/{album}/{track:02} - {title}.{ext}`.
pub fn validate(template: &str) -> Result<(), String> {
    let parts = parse(template)?;
    if !parts
        .iter()
        .any(|part| matches!(part, Part::Field { name: "ext", .. }))
    {
        return Err("a layout needs the {ext} field".to_string());
    }
    let hidden = |segment: &str| segment.is_empty() || segment.starts_with('.');
    if template.contains('\\') || template.split('/').any(hidden) {
        return Err(
            "a layout must be a relative path with / separators and no empty or hidden segments"
                .to_string(),
        );
    }
    Ok(())
}

/// Render a relative path. Values can never add path segments.
pub fn render(template: &str, fields: &LayoutFields) -> Result<String, String> {
    validate(template)?;
    let mut path = String::new();
    for part in parse(template)? {
        match part {
            Part::Literal(text) => path.push_str(text),
            Part::Field { name, width } => path.push_str(&value(name, width, fields)),
        }
    }
    let segments: Vec<_> = path.split('/').map(safe_segment).collect();
    Ok(segments.join("/"))
}

fn value(name: &str, width: usize, fields: &LayoutFields) -> String {
    let text = |value: &Option<String>, fallback: &str| {
        let clean = sanitize(value.as_deref().unwrap_or_default());
        if clean.is_empty() {
            fallback.to_string()
        } else {
            clean
        }
    };
    match name {
        "artist" => text(&fields.artist, "Unknown Artist"),
        "album_artist" => text(
            &fields
                .album_artist
                .clone()
                .or_else(|| fields.artist.clone()),
            "Unknown Artist",
        ),
        "year" => year(fields.release_date.as_deref()).to_string(),
        "disc_prefix" if fields.disc_count > 1 => format!("{}-", fields.disc),
        "disc_prefix" => String::new(),
        "album" => text(&fields.album, "Unknown Album"),
        "title" => text(&fields.title, "Untitled"),
        "disc" => format!("{:0width$}", fields.disc),
        "track" => format!("{:0width$}", fields.track),
        _ => sanitize(&fields.ext),
    }
}

fn year(date: Option<&str>) -> &str {
    let year = date.and_then(|date| date.trim().get(..4));
    year.filter(|year| year.bytes().all(|b| b.is_ascii_digit()))
        .unwrap_or("0000")
}

/// Replace characters that are separators or invalid on common file systems.
fn sanitize(value: &str) -> String {
    let replace = |c: char| match c {
        '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
        c if c.is_control() => '_',
        c => c,
    };
    let clean: String = value.trim().chars().map(replace).collect();
    let end = (0..=MAX_FIELD_BYTES.min(clean.len()))
        .rev()
        .find(|end| clean.is_char_boundary(*end))
        .unwrap_or(0);
    clean[..end].trim().to_string()
}

/// Avoid hidden segments, `..`, trailing dots (lost on Windows) and names
/// Windows reserves for devices.
fn safe_segment(segment: &str) -> String {
    let segment = segment.trim_end_matches(['.', ' ']);
    let stem = segment.split('.').next().unwrap_or_default();
    let numbered = |prefix: &str| {
        let rest = stem.get(..3).filter(|p| p.eq_ignore_ascii_case(prefix));
        rest.is_some() && stem.len() == 4 && stem.ends_with(|c: char| c.is_ascii_digit())
    };
    let reserved = ["con", "prn", "aux", "nul"]
        .iter()
        .any(|name| stem.eq_ignore_ascii_case(name));
    if segment.is_empty()
        || segment.starts_with('.')
        || reserved
        || numbered("com")
        || numbered("lpt")
    {
        return format!("_{segment}");
    }
    segment.to_string()
}

fn parse(template: &str) -> Result<Vec<Part<'_>>, String> {
    let mut parts = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find(['{', '}']) {
        let (literal, tail) = rest.split_at(start);
        parts.push(Part::Literal(literal));
        let field = tail.strip_prefix('{').and_then(|tail| tail.split_once('}'));
        let (field, after) = field.ok_or("unbalanced braces in the layout")?;
        parts.push(parse_field(field)?);
        rest = after;
    }
    parts.push(Part::Literal(rest));
    Ok(parts)
}

fn parse_field(field: &str) -> Result<Part<'_>, String> {
    let (name, format) = field.split_once(':').unwrap_or((field, ""));
    if !FIELDS.contains(&name) {
        return Err(format!(
            "unknown layout field {{{name}}}, expected one of {}",
            FIELDS.join(", ")
        ));
    }
    let width = match format {
        "" => 0,
        _ if !matches!(name, "disc" | "track") => {
            return Err(format!("{{{name}}} does not take a width"));
        }
        width => match width.strip_prefix('0').unwrap_or(width).parse() {
            Ok(width @ 1..=9) => width,
            _ => return Err(format!("invalid width in {{{field}}}")),
        },
    };
    Ok(Part::Field { name, width })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DEFAULT_LAYOUT;

    fn fields(artist: &str, album: &str, title: &str) -> LayoutFields {
        LayoutFields {
            artist: Some(artist.into()),
            album: Some(album.into()),
            disc: 1,
            track: 7,
            title: Some(title.into()),
            ext: "flac".into(),
            ..Default::default()
        }
    }

    #[test]
    fn default_layout_is_readable() {
        let path = render(
            DEFAULT_LAYOUT,
            &fields("Low", "Things We Lost", "Laser Beam"),
        );
        assert_eq!(path.unwrap(), "Low/Things We Lost/1-07 - Laser Beam.flac");
        let unknown = LayoutFields {
            ext: "mp3".into(),
            ..Default::default()
        };
        assert_eq!(
            render(DEFAULT_LAYOUT, &unknown).unwrap(),
            "Unknown Artist/Unknown Album/0-00 - Untitled.mp3"
        );
    }

    #[test]
    fn discs_are_only_named_when_there_are_several() {
        const LAYOUT: &str =
            "{album_artist}/{year} - {album}/{disc_prefix}{track:02} - {title}.{ext}";
        let mut fields = LayoutFields {
            release_date: Some("1977-01-23".into()),
            disc_count: 1,
            ..fields("A/B", "Animals", "Dogs")
        };
        let path = render(LAYOUT, &fields).unwrap();
        assert_eq!(path, "A_B/1977 - Animals/07 - Dogs.flac");
        fields.album_artist = Some("C:D".into());
        (fields.disc, fields.disc_count) = (2, 2);
        for unknown in [None, Some("197"), Some("19é7"), Some("????-01")] {
            fields.release_date = unknown.map(Into::into);
            let path = render(LAYOUT, &fields).unwrap();
            assert_eq!(path, "C_D/0000 - Animals/2-07 - Dogs.flac");
        }
    }

    #[test]
    fn metadata_cannot_escape_the_volume() {
        let path = render(DEFAULT_LAYOUT, &fields("AC/DC", "..", "a:b\\../../c\n?")).unwrap();
        assert_eq!(path, "AC_DC/_/1-07 - a_b_.._.._c__.flac");
        let path = render("{artist}/{album}.{ext}", &fields("../..", " . ", "")).unwrap();
        assert_eq!(path, "_.._/_..flac");
        let path = render("{artist}/{title}.{ext}", &fields("NUL", "", "com1")).unwrap();
        assert_eq!(path, "_NUL/_com1.flac");
        for segment in ["", ".", "..", "...", ".hidden"] {
            let safe = safe_segment(segment);
            assert!(safe.starts_with('_'), "{segment} -> {safe}");
        }
    }

    #[test]
    fn long_names_are_cut_at_character_boundaries() {
        let path = render("{title}.{ext}", &fields("", "", &"é".repeat(300))).unwrap();
        assert!(path.len() <= 200 && path.ends_with("é.flac"), "{path}");
    }

    #[test]
    fn bad_templates_are_refused() {
        for template in [
            "{artist}/{title}",
            "/{title}.{ext}",
            "../{title}.{ext}",
            "a//{title}.{ext}",
            "a\\{title}.{ext}",
            "{titel}.{ext}",
            "{title.{ext}",
            "{title}}.{ext}",
            "{title:02}.{ext}",
            "{track:x}.{ext}",
            "{year:02}.{ext}",
            "{disc_prefix:2}.{ext}",
        ] {
            assert!(validate(template).is_err(), "{template}");
        }
        validate("{track:2} {title}.{ext}").unwrap();
    }
}
