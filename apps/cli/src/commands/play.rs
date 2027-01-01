//! `dsot play`: one track or a whole queue, on the speakers of this computer.

use anyhow::Result;
use clap::{ArgGroup, Args};
use dsot_core::model::EntityId;

use crate::context::Context;

#[cfg(feature = "audio")]
mod queue;

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("what").required(true)))]
#[cfg_attr(not(feature = "audio"), allow(dead_code, reason = "cannot play"))]
pub struct PlayArgs {
    /// A recording, of which the best file is played, or an audio file.
    #[arg(group = "what")]
    id: Option<EntityId>,
    /// Go on with a queue, also one of another device.
    #[arg(long, group = "what", value_name = "QUEUE_ID")]
    queue: Option<EntityId>,
    /// Start a queue with a playlist.
    #[arg(long, group = "what", value_name = "PLAYLIST_ID")]
    playlist: Option<EntityId>,
    /// Start a queue with the tracks of a release.
    #[arg(long, group = "what", value_name = "RELEASE_ID")]
    release: Option<EntityId>,
    /// In percent.
    #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u8).range(..=100))]
    volume: u8,
}

#[cfg(not(feature = "audio"))]
#[allow(clippy::unused_async, reason = "the same as with audio")]
pub async fn run(_: &PlayArgs, _: &Context) -> Result<()> {
    anyhow::bail!(
        "this `dsot` was built without audio playback, like the one in the Docker image; \
         use the web interface, or `dsot` from the releases, to listen to music"
    )
}

#[cfg(feature = "audio")]
pub async fn run(args: &PlayArgs, context: &Context) -> Result<()> {
    let Some(id) = args.id else {
        return queue::run(args, context).await;
    };
    let session = context.open_files()?;
    let prepared = tokio::select! {
        prepared = audio::prepare(id, &session) => prepared.map(Some),
        stopped = tokio::signal::ctrl_c() => stopped.map(|()| None).map_err(Into::into),
    };
    // Others may use the library while the music plays.
    session.close().await?;
    if let Some(prepared) = prepared? {
        play_or_stop(prepared, args.volume, context).await?;
    }
    Ok(())
}

/// Returns `false` if the user stopped it.
#[cfg(feature = "audio")]
async fn play_or_stop(
    prepared: dsot_core::playback::PreparedTrack,
    volume: u8,
    context: &Context,
) -> Result<bool> {
    tokio::select! {
        result = audio::play(prepared, volume, context) => result.map(|()| true),
        stopped = tokio::signal::ctrl_c() => {
            audio::end_line(context);
            Ok(stopped.map(|()| false)?)
        }
    }
}

#[cfg(feature = "audio")]
mod audio {
    use std::io::{IsTerminal, Write};
    use std::time::Duration;

    use anyhow::bail;
    use dsot_core::model::{AudioAsset, Recording};
    use dsot_core::playback::{
        AudioEngine, PlaybackSnapshot, PlaybackStatus, PlaybackTrack, PreparedTrack,
    };

    use super::*;
    use crate::commands::file::{FileSession, SourceArgs};
    use crate::commands::format::duration;

    /// Between two updates of the elapsed time.
    const REFRESH: Duration = Duration::from_millis(250);

    /// Returns at the end of the track. Stops playing when dropped.
    pub async fn play(prepared: PreparedTrack, volume: u8, context: &Context) -> Result<()> {
        let PreparedTrack { track, path, .. } = prepared;
        let engine = AudioEngine::new();
        engine.set_volume(f32::from(volume) / 100.0)?;
        engine.play(track.clone(), path)?;
        context.output.emit(&track, || describe(&track))?;
        loop {
            let now = engine.snapshot();
            match now.status {
                PlaybackStatus::Playing => show_progress(context, &now),
                PlaybackStatus::Error => {
                    end_line(context);
                    bail!(now.error.unwrap_or_default());
                }
                _ => break,
            }
            tokio::time::sleep(REFRESH).await;
        }
        end_line(context);
        // The device still has the last moment.
        tokio::time::sleep(REFRESH).await;
        Ok(())
    }

    /// Get the best file that is available.
    pub async fn prepare(id: EntityId, session: &FileSession) -> Result<PreparedTrack> {
        let mut failure = None;
        for asset in assets(id, session)? {
            if session.storage.resolve(&asset.blake3).await?.is_none() {
                eprintln!("fetching the file…");
            }
            match session.fetch(asset.id, &SourceArgs::default()).await {
                Ok(fetched) => {
                    let track = session
                        .with_library(|library| Ok(PlaybackTrack::describe(library, asset)?))?;
                    return Ok(PreparedTrack {
                        track,
                        path: fetched.path,
                        downloaded: fetched.downloaded,
                    });
                }
                Err(error) => {
                    failure.get_or_insert(error);
                }
            }
        }
        match failure {
            Some(error) => Err(error),
            None => bail!("there is no audio file of this recording"),
        }
    }

    fn assets(id: EntityId, session: &FileSession) -> Result<Vec<AudioAsset>> {
        session.with_library(|library| {
            if let Some(asset) = library.get::<AudioAsset>(id)? {
                return Ok(vec![asset]);
            }
            if library.get::<Recording>(id)?.is_none() {
                bail!("there is no recording or audio file {id}");
            }
            Ok(library.playable_assets_of(id)?)
        })
    }

    fn describe(track: &PlaybackTrack) -> String {
        let artist = track.artist.as_ref();
        let artist = artist.map_or_else(String::new, |artist| format!("{artist} – "));
        let release = track.release_title.as_ref();
        let release = release.map_or_else(String::new, |title| format!(", from \"{title}\""));
        format!("{artist}{}{release} ({})", track.title, track.codec)
    }

    fn is_live(context: &Context) -> bool {
        !context.output.json && std::io::stdout().is_terminal()
    }

    fn show_progress(context: &Context, now: &PlaybackSnapshot) {
        if is_live(context) {
            let elapsed = duration(now.position_ms);
            let total = now.duration_ms.map_or_else(|| "?".to_string(), duration);
            print!("\r{elapsed} / {total}  (Ctrl-C stops)\x1b[K");
            let _ = std::io::stdout().flush(); // only cosmetic
        }
    }

    /// Whatever is printed next must not be on the line of the progress.
    pub fn end_line(context: &Context) {
        if is_live(context) {
            println!();
        }
    }
}
