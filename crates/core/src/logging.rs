//! Logging to the console and a file at the same time.

use std::fmt::Arguments;
use std::fs::{self, OpenOptions};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use fern::{Dispatch, FormatCallback};
use log::{LevelFilter, Record};

use crate::config::LogLevel;
use crate::error::{DsotError, Result};

/// Crates that follow the configured level; others only log warnings.
const OWN_TARGETS: &[&str] = &[
    "dsot",
    "dsot_core",
    "dsot_desktop",
    "dsot_ffi",
    "music_brainz",
];

#[derive(Debug, Clone, Copy)]
pub struct LoggingOptions<'a> {
    pub level: LogLevel,
    /// Appended to, and created with its folders if necessary.
    pub file: Option<&'a Path>,
    /// Write to stderr.
    pub console: bool,
}

/// Install the logger of this process. `RUST_LOG` takes precedence over the
/// level. Does nothing if there is a logger already.
pub fn init(options: LoggingOptions<'_>) -> Result<()> {
    install(build_dispatch(options)?);
    Ok(())
}

/// Install a logger that was extended by the application.
pub fn install(dispatch: Dispatch) {
    let (max_level, logger) = dispatch.into_log();
    if log::set_boxed_logger(logger).is_ok() {
        log::set_max_level(max_level);
    }
}

pub fn build_dispatch(options: LoggingOptions<'_>) -> Result<Dispatch> {
    build(options, std::env::var("RUST_LOG").ok().as_deref())
}

fn build(options: LoggingOptions<'_>, directives: Option<&str>) -> Result<Dispatch> {
    let directives = directives.map(str::trim).filter(|text| !text.is_empty());
    let mut dispatch = match directives {
        Some(directives) => with_directives(directives),
        None => with_level(options.level),
    }
    .format(format_record);
    if options.console {
        dispatch = dispatch.chain(std::io::stderr());
    }
    if let Some(path) = options.file {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(DsotError::io(path))?;
        }
        let file = OpenOptions::new().create(true).append(true).open(path);
        dispatch = dispatch.chain(file.map_err(DsotError::io(path))?);
    }
    Ok(dispatch)
}

const fn filter(level: LogLevel) -> LevelFilter {
    match level {
        LogLevel::Trace => LevelFilter::Trace,
        LogLevel::Debug => LevelFilter::Debug,
        LogLevel::Info => LevelFilter::Info,
        LogLevel::Warn => LevelFilter::Warn,
        LogLevel::Error => LevelFilter::Error,
    }
}

fn with_level(level: LogLevel) -> Dispatch {
    let dispatch = Dispatch::new().level(LevelFilter::Warn);
    let dispatch = OWN_TARGETS.iter().fold(dispatch, |dispatch, target| {
        dispatch.level_for(*target, filter(level))
    });
    match level {
        LogLevel::Debug | LogLevel::Trace => dispatch,
        // Stray packets are normal on the internet and not worth a warning.
        _ => dispatch.level_for("iroh::protocol", LevelFilter::Error),
    }
}

/// Like `debug` or `warn,dsot_core=trace,iroh`; anything else is ignored.
fn with_directives(directives: &str) -> Dispatch {
    let mut dispatch = Dispatch::new().level(LevelFilter::Off);
    for directive in directives.split(',').map(str::trim) {
        dispatch = match directive.split_once('=') {
            Some((module, level)) => match level.trim().parse() {
                Ok(level) => dispatch.level_for(module.trim().to_string(), level),
                Err(_) => dispatch,
            },
            None if directive.is_empty() => dispatch,
            None => match directive.parse::<LevelFilter>() {
                Ok(level) => dispatch.level(level),
                Err(_) => dispatch.level_for(directive.to_string(), LevelFilter::Trace),
            },
        };
    }
    dispatch
}

fn format_record(out: FormatCallback<'_>, message: &Arguments<'_>, record: &Record<'_>) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = timestamp(now.map_or(0, |elapsed| elapsed.as_secs()));
    let (level, target) = (record.level(), record.target());
    out.finish(format_args!("[{now} {level} {target}] {message}"));
}

/// Seconds since 1970 as `2026-12-29T23:00:00Z`.
fn timestamp(seconds: u64) -> String {
    let (days, time) = (seconds / 86_400, seconds % 86_400);
    // Years start in March, so that leap days come last (Howard Hinnant's
    // `civil_from_days`).
    let shifted = days + 719_468;
    let (era, day_of_era) = (shifted / 146_097, shifted % 146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    let (hour, minute, second) = (time / 3_600, time / 60 % 60, time % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use log::Level;

    use super::*;

    /// What ends up in the file after logging one line per target and level.
    fn logged(level: LogLevel, directives: Option<&str>, records: &[(&str, Level)]) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("logs/deep/dsot.log");
        for (target, level_of_record) in records {
            // Reopened each time: files are appended to.
            let options = LoggingOptions {
                level,
                file: Some(&path),
                console: false,
            };
            let (_, logger) = build(options, directives).unwrap().into_log();
            logger.log(
                &Record::builder()
                    .target(target)
                    .level(*level_of_record)
                    .args(format_args!("hello"))
                    .build(),
            );
        }
        let text = fs::read_to_string(&path).unwrap();
        text.lines().map(str::to_string).collect()
    }

    #[test]
    fn records_are_filtered_by_level_and_crate() {
        let records = [
            ("dsot_core::sync", Level::Info),
            ("dsot_core::sync", Level::Debug),
            ("reqwest", Level::Info),
            ("iroh::protocol::router", Level::Warn),
            ("iroh::endpoint", Level::Warn),
        ];
        let lines = logged(LogLevel::Info, None, &records);
        let ends: Vec<_> = lines.iter().map(|l| l.split_once(' ').unwrap().1).collect();
        assert_eq!(
            ends,
            ["INFO dsot_core::sync] hello", "WARN iroh::endpoint] hello"]
        );
        assert!(lines[0].starts_with("[20") && lines[0].contains("Z INFO"));
        assert_eq!(logged(LogLevel::Debug, None, &records).len(), 4);
    }

    #[test]
    fn rust_log_replaces_the_level() {
        let records = [
            ("dsot_core::sync", Level::Debug),
            ("reqwest", Level::Info),
            ("iroh", Level::Trace),
        ];
        let count = |directives| logged(LogLevel::Error, Some(directives), &records).len();
        assert_eq!(count("trace"), 3);
        assert_eq!(count("info, dsot_core::sync=debug"), 2);
        assert_eq!(count("iroh,bogus=loud"), 1);
    }

    #[test]
    fn unusable_files_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let options = LoggingOptions {
            level: LogLevel::Info,
            file: Some(dir.path()),
            console: true,
        };
        let error = build(options, None).err().unwrap();
        assert!(matches!(error, DsotError::Io { path, .. } if path == dir.path()));
    }

    #[test]
    fn timestamps_are_iso_8601() {
        for (seconds, expected) in [
            (0, "1970-01-01T00:00:00Z"),
            (951_782_399, "2000-02-28T23:59:59Z"),
            (951_782_400, "2000-02-29T00:00:00Z"),
            (1_798_585_200, "2026-12-29T23:00:00Z"),
            (4_102_444_800, "2100-01-01T00:00:00Z"),
        ] {
            assert_eq!(timestamp(seconds), expected);
        }
    }
}
