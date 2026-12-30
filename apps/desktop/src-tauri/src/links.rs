//! Links that ask for a new window, like the one to an issue on GitHub.

use tauri::Runtime;
use tauri::webview::NewWindowResponse;
use url::Url;

/// Show a page in the browser of the system, and never in a window of DSOT.
pub fn open_in_browser<R: Runtime>(url: &Url) -> NewWindowResponse<R> {
    if !is_web_page(url) {
        log::warn!("not opening a link that is not a web page");
    } else if let Err(error) = open::that_detached(url.as_str()) {
        log::warn!("cannot open the browser: {error}");
    }
    NewWindowResponse::Deny
}

/// Anything else could start a program.
fn is_web_page(url: &Url) -> bool {
    matches!(url.scheme(), "https" | "http")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_pages_are_opened() {
        for (url, expected) in [
            ("https://github.com/me/music/issues/42", true),
            ("http://nas:8080", true),
            ("file:///usr/bin/true", false),
            ("mailto:me@example.org", false),
        ] {
            assert_eq!(is_web_page(&Url::parse(url).unwrap()), expected, "{url}");
        }
    }
}
