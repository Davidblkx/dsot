//! The end of the log file, without credentials.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use regex::Regex;

use crate::error::{DsotError, Result};

const MAX_LINES: usize = 200;
const MAX_BYTES: u64 = 32 * 1024;
const HIDDEN: &str = "[REDACTED]";
/// Passwords in addresses, and tokens of requests, DSOT and GitHub. What the
/// groups match is kept.
const PATTERNS: [&str; 2] = [
    r"(://[^\s/:@]*:)[^\s/@]+(@)",
    r"(?i)(\bbearer[ \t]+|token=)\S+|dsot_tok_[0-9a-f]+|github_pat_\S+|gh[opsur]_\S+()",
];

/// Empty if there is no file. `secrets` are hidden wherever they appear.
pub(super) async fn read(file: &Path, secrets: &[&str]) -> Result<String> {
    let path = file.to_path_buf();
    let tail = tokio::task::spawn_blocking(move || tail(path)).await;
    let text = tail.map_err(|error| DsotError::Aborted(error.to_string()))??;
    redact(text, secrets)
}

fn tail(path: PathBuf) -> Result<String> {
    if !path.is_file() {
        return Ok(String::new());
    }
    let read = || {
        let mut file = File::open(&path)?;
        // One more, to know whether the first line is a whole one.
        let start = file.metadata()?.len().saturating_sub(MAX_BYTES + 1);
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        Ok((start > 0, bytes))
    };
    let (is_cut, bytes) = read().map_err(DsotError::io(&path))?;
    let text = String::from_utf8_lossy(&bytes);
    // Half a secret would not be recognized.
    let text = match text.split_once('\n') {
        Some((_, rest)) if is_cut => rest,
        None if is_cut => "",
        _ => &text,
    };
    let lines: Vec<_> = text.lines().collect();
    Ok(lines[lines.len().saturating_sub(MAX_LINES)..].join("\n"))
}

fn redact(mut text: String, secrets: &[&str]) -> Result<String> {
    for secret in secrets.iter().map(|secret| secret.trim()) {
        if !secret.is_empty() {
            text = text.replace(secret, HIDDEN);
        }
    }
    for pattern in PATTERNS {
        let pattern = Regex::new(pattern);
        let pattern = pattern.map_err(|error| DsotError::Aborted(error.to_string()))?;
        let hidden = pattern.replace_all(&text, format!("${{1}}{HIDDEN}${{2}}"));
        text = hidden.into_owned();
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_are_hidden() {
        for (line, expected) in [
            (
                "Authorization: Bearer abc.def x",
                "Authorization: Bearer [REDACTED] x",
            ),
            ("bearer  abc", "bearer  [REDACTED]"),
            ("GET /?token=abc&x=1 200", "GET /?token=[REDACTED] 200"),
            ("Discogs token=abc", "Discogs token=[REDACTED]"),
            ("a dsot_tok_09afAF, b", "a [REDACTED], b"),
            (
                "github_pat_11A_b ghp_abc gho_abc",
                "[REDACTED] [REDACTED] [REDACTED]",
            ),
            (
                "https://me:pass@example.com/x",
                "https://me:[REDACTED]@example.com/x",
            ),
            ("key AKIA1 used", "key [REDACTED] used"),
            (
                "the bearer\nhttp://host:80/a",
                "the bearer\nhttp://host:80/a",
            ),
        ] {
            let hidden = redact(line.to_string(), &["AKIA1", " "]).unwrap();
            assert_eq!(hidden, expected);
        }
    }

    #[test]
    fn only_the_last_whole_lines_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dsot.log");
        assert_eq!(tail(path.clone()).unwrap(), "");
        let read = |text: String| {
            std::fs::write(&path, text).unwrap();
            tail(path.clone()).unwrap()
        };
        assert_eq!(read("a\nb\n".into()), "a\nb");
        let many: String = (0..300).map(|n| format!("{n}\n")).collect();
        let last = read(many);
        assert!(last.starts_with("100\n") && last.ends_with("\n299"));
        // The first line that fits is only half there.
        let long = format!("{}\n", "x".repeat(999));
        let last = read(long.repeat(40));
        assert_eq!(last.lines().count(), 32);
        assert!(last.lines().all(|line| line.len() == 999));
        assert_eq!(read("x".repeat(40_000)), "");
    }
}
