//! Quantities as people like to read them.

/// `3:45`, or `1:02:03` for long recordings.
pub fn duration(ms: u64) -> String {
    let seconds = ms / 1000;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        return format!("{hours}:{minutes:02}:{seconds:02}");
    }
    format!("{minutes}:{seconds:02}")
}

/// `12.4 MiB`
pub fn bytes(count: u64) -> String {
    const UNITS: [&str; 5] = ["KiB", "MiB", "GiB", "TiB", "PiB"];
    if count < 1024 {
        return format!("{count} B");
    }
    let mut size = 1024;
    let mut units = UNITS.iter();
    let mut unit = units.next();
    // Integers only: rounded tenths of the current unit.
    let tenths = loop {
        let tenths = (u128::from(count) * 10 + size / 2) / size;
        match units.next() {
            Some(next) if tenths >= 10_240 => unit = Some(next),
            _ => break tenths,
        }
        size *= 1024;
    };
    let unit = unit.copied().unwrap_or_default();
    format!("{}.{} {unit}", tenths / 10, tenths % 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantities_are_readable() {
        assert_eq!(duration(225_999), "3:45");
        assert_eq!(duration(3_723_000), "1:02:03");
        assert_eq!(bytes(1023), "1023 B");
        assert_eq!(bytes(1024), "1.0 KiB");
        assert_eq!(bytes(13_002_342), "12.4 MiB");
        assert_eq!(bytes((1 << 20) - 1), "1.0 MiB");
        assert_eq!(bytes(5 << 40), "5.0 TiB");
        assert!(bytes(u64::MAX).ends_with(" PiB"));
    }
}
