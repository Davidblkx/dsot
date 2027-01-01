mod commands;
mod context;
mod http;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

use commands::{
    album, artist, catalog, composer, config, device, file, http as http_auth, inbox, init, mb,
    play, playlist, queue, recording, release, release_group, search, serve, storage, sync, track,
    web,
};
use context::{ConfigSources, Context, Output};

#[derive(Debug, Parser)]
#[command(
    name = "dsot",
    version,
    about = "DSOT — local-first, peer-to-peer music library manager"
)]
struct Cli {
    /// Read configuration from this file, on top of the OS config file.
    #[arg(long, global = true, value_name = "PATH")]
    config: Option<PathBuf>,

    /// Use this data directory instead of the configured one.
    #[arg(long, global = true, value_name = "PATH")]
    data_dir: Option<PathBuf>,

    /// Print machine-readable JSON.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print DSOT CLI and core runtime information.
    Info,
    /// Set up this device: data directory, device key and database.
    Init(init::InitArgs),
    /// Create, inspect and validate the device configuration.
    #[command(subcommand)]
    Config(config::ConfigCommand),
    /// Manage artists.
    #[command(subcommand)]
    Artist(artist::ArtistCommand),
    /// List albums, and set their year, default release and composers.
    #[command(subcommand)]
    Album(album::AlbumCommand),
    /// Manage composers, such as those of classical music.
    #[command(subcommand)]
    Composer(composer::ComposerCommand),
    /// Manage release groups (albums, singles, EPs…).
    #[command(subcommand)]
    ReleaseGroup(release_group::ReleaseGroupCommand),
    /// Manage releases (concrete editions).
    #[command(subcommand)]
    Release(release::ReleaseCommand),
    /// Manage recordings.
    #[command(subcommand)]
    Recording(recording::RecordingCommand),
    /// Manage tracks.
    #[command(subcommand)]
    Track(track::TrackCommand),
    /// Capture things now, sort them out later.
    #[command(subcommand)]
    Inbox(inbox::InboxCommand),
    /// Search the whole library.
    Search(search::SearchArgs),
    /// Search and import from online catalogs: Deezer, MusicBrainz, Discogs.
    #[command(subcommand)]
    Catalog(catalog::CatalogCommand),
    /// Search and import from MusicBrainz.
    #[command(subcommand)]
    Mb(mb::MbCommand),
    /// Index, fetch and copy audio files.
    #[command(subcommand)]
    File(file::FileCommand),
    /// Play a recording, audio file, queue, playlist or release on this
    /// computer.
    Play(play::PlayArgs),
    /// Manage playlists.
    #[command(subcommand)]
    Playlist(playlist::PlaylistCommand),
    /// See and change what your devices play.
    #[command(subcommand)]
    Queue(queue::QueueCommand),
    /// Inspect the places where audio files are stored.
    #[command(subcommand)]
    Storage(storage::StorageCommand),
    /// Pair and manage your devices.
    #[command(subcommand)]
    Device(device::DeviceCommand),
    /// Sync with one paired device, or with all of them.
    Sync(sync::SyncArgs),
    /// Set who can use the HTTP API and web interface.
    #[command(subcommand)]
    Http(http_auth::HttpCommand),
    /// Install the web interface.
    #[command(subcommand)]
    Web(web::WebCommand),
    /// Stay online so paired devices can sync at any time.
    Serve(serve::ServeArgs),
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let output = Output { json: cli.json };
    let sources = ConfigSources::new(cli.config, cli.data_dir);

    let command = match cli.command {
        Command::Info => return info(output),
        Command::Config(command) => return config::run(command, &sources, output),
        command => command,
    };
    let context = Context::load(&sources, output)?;
    tokio::runtime::Runtime::new()?.block_on(run(command, &sources, &context))
}

fn info(output: Output) -> Result<()> {
    let versions = serde_json::json!({
        "cli": env!("CARGO_PKG_VERSION"),
        "core": dsot_core::CORE_VERSION,
    });
    output.emit(&versions, || {
        format!(
            "dsot-cli v{}\ndsot-core v{}",
            env!("CARGO_PKG_VERSION"),
            dsot_core::CORE_VERSION
        )
    })
}

async fn run(command: Command, sources: &ConfigSources, context: &Context) -> Result<()> {
    match command {
        Command::Info | Command::Config(_) => Ok(()), // handled without a context
        Command::Init(args) => init::run(args, sources, context),
        Command::Artist(command) => artist::run(command, context).await,
        Command::Album(command) => album::run(command, sources, context).await,
        Command::Composer(command) => composer::run(command, sources, context).await,
        Command::ReleaseGroup(command) => release_group::run(command, context),
        Command::Release(command) => release::run(command, sources, context).await,
        Command::Recording(command) => recording::run(command, context),
        Command::Track(command) => track::run(command, context),
        Command::Inbox(command) => inbox::run(command, context),
        Command::Search(args) => search::run(&args, context),
        Command::Catalog(command) => catalog::run(command, context).await,
        Command::Mb(command) => mb::run(command, context).await,
        command => run_on_device(command, sources, context).await,
    }
}

/// The commands for files, music and other devices.
async fn run_on_device(command: Command, sources: &ConfigSources, context: &Context) -> Result<()> {
    match command {
        Command::File(command) => file::run(command, context).await,
        Command::Play(args) => play::run(&args, context).await,
        Command::Playlist(command) => playlist::run(command, sources, context).await,
        Command::Queue(command) => queue::run(command, sources, context).await,
        Command::Storage(command) => storage::run(command, sources, context).await,
        Command::Device(command) => device::run(command, context).await,
        Command::Sync(args) => sync::run(args, context).await,
        Command::Http(command) => http_auth::run(command, context),
        Command::Web(command) => web::run(command, context).await,
        Command::Serve(args) => serve::run(args, sources, context).await,
        _ => anyhow::bail!("`run` has to handle this command"),
    }
}
