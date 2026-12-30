//! The Markdown of an issue.

use super::CreateGitHubIssueRequest;
use crate::CORE_VERSION;

/// GitHub accepts 65,536 characters.
const MAX_CHARS: usize = 60_000;
/// Apps fill in the context, so nobody would notice something very long.
const MAX_FIELD_CHARS: usize = 300;

/// `log` can be empty. Its beginning is left out if there is too much.
pub(super) fn render(request: &CreateGitHubIssueRequest, log: &str) -> String {
    let description = match request.description.trim() {
        "" => "_No description provided._",
        text => text,
    };
    let context = &request.context;
    let rows = [
        ("DSOT version", Some(CORE_VERSION)),
        ("Platform", Some(context.platform.as_str())),
        ("Screen", Some(context.screen.as_str())),
        ("Viewport", context.viewport.as_deref()),
        ("Client", context.client_info.as_deref()),
    ];
    let mut body = format!("{description}\n\n### Context\n\n| | |\n| --- | --- |\n");
    for (name, value) in rows {
        let value = cell(value.unwrap_or_default());
        if !value.is_empty() {
            body.push_str(&format!("| {name} | {value} |\n"));
        }
    }
    if !log.is_empty() {
        let fence = fence(log);
        let start = format!("\n<details><summary>Recent logs</summary>\n\n{fence}text\n");
        let end = format!("\n{fence}\n\n</details>\n");
        let used = [&body, &start, &end].map(|text| text.chars().count());
        let room = MAX_CHARS.saturating_sub(used.iter().sum());
        body = [&body, &start, last_lines(log, room), &end].concat();
    }
    body
}

/// Text that stays in its cell of a table.
fn cell(text: &str) -> String {
    let text: String = text.chars().take(MAX_FIELD_CHARS).collect();
    let words: Vec<_> = text.split_whitespace().collect();
    words.join(" ").replace('\\', "\\\\").replace('|', "\\|")
}

/// Longer than any row of backticks in the text, which could end it.
fn fence(text: &str) -> String {
    let rows = text.split(|c| c != '`').map(str::len);
    "`".repeat(rows.max().unwrap_or_default().max(2) + 1)
}

/// The last whole lines with at most this many characters.
fn last_lines(text: &str, max_chars: usize) -> &str {
    let mut room = max_chars;
    let mut start = text.len();
    for line in text.split_inclusive('\n').rev() {
        let count = line.chars().count();
        if count > room {
            break;
        }
        room -= count;
        start -= line.len();
    }
    &text[start..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::github::{IssueContext, MAX_DESCRIPTION_CHARS};

    fn request(description: &str) -> CreateGitHubIssueRequest {
        CreateGitHubIssueRequest {
            description: description.to_string(),
            context: IssueContext {
                platform: "web".to_string(),
                screen: "/a|b\n# c".to_string(),
                viewport: Some(" ".to_string()),
                client_info: None,
            },
            ..Default::default()
        }
    }

    #[test]
    fn the_context_is_a_table() {
        let body = render(&request(" "), "");
        let expected = format!(
            "_No description provided._\n\n### Context\n\n| | |\n| --- | --- |\n\
             | DSOT version | {CORE_VERSION} |\n| Platform | web |\n| Screen | /a\\|b # c |\n"
        );
        assert_eq!(body, expected);
    }

    #[test]
    fn logs_cannot_leave_their_block() {
        let body = render(&request("x"), "a\n````\nb");
        assert!(body.contains("\n`````text\na\n````\nb\n`````\n\n</details>\n"));
        assert!(render(&request("x"), "a").contains("\n```text\na\n```\n"));
    }

    #[test]
    fn long_reports_lose_the_oldest_lines() {
        let description = "ü".repeat(MAX_DESCRIPTION_CHARS);
        let line = format!("{}\n", "y".repeat(99));
        let log = format!("oldest\n{}newest", line.repeat(320));
        let body = render(&request(&description), &log);
        let count = body.chars().count();
        assert!(count <= MAX_CHARS && count > MAX_CHARS - 200, "{count}");
        assert!(body.contains(&description) && body.contains("newest\n```\n\n</details>"));
        assert!(!body.contains("oldest"));
        assert!(body.contains(&format!("```text\n{line}")), "whole lines");
    }
}
