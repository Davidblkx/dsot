use anyhow::Result;
use clap::Args;

use super::{artist, composer, inbox, playlist, recording, release, release_group, track};
use crate::context::Context;

#[derive(Debug, Args)]
pub struct SearchArgs {
    /// Words to look for; each one matches the start of a word.
    #[arg(required = true)]
    query: Vec<String>,
}

pub fn run(args: &SearchArgs, context: &Context) -> Result<()> {
    let query = args.query.join(" ");
    let results = context.open_store()?.library().search(&query)?;
    context.output.emit(&results, || {
        let sections: Vec<String> = [
            section("Artists", &results.artists, artist::line),
            section("Composers", &results.composers, composer::line),
            section(
                "Release groups",
                &results.release_groups,
                release_group::line,
            ),
            section("Releases", &results.releases, release::line),
            section("Recordings", &results.recordings, recording::line),
            section("Tracks", &results.tracks, track::line),
            section("Playlists", &results.playlists, playlist::line),
            section("Inbox", &results.inbox_items, inbox::line),
        ]
        .into_iter()
        .flatten()
        .collect();
        if sections.is_empty() {
            return "nothing found".to_string();
        }
        sections.join("\n")
    })
}

fn section<E>(title: &str, items: &[E], line: fn(&E) -> String) -> Option<String> {
    let lines: Vec<_> = items
        .iter()
        .map(|item| format!("  {}", line(item)))
        .collect();
    (!lines.is_empty()).then(|| format!("{title}:\n{}", lines.join("\n")))
}
