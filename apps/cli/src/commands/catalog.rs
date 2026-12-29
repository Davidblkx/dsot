use anyhow::{Result, bail};
use clap::Subcommand;
use dsot_core::catalog::{
    CatalogProvider, CatalogReleaseSummary, CatalogSearchQuery, ProviderChain, ProviderStatus,
    save_catalog_release,
};
use serde::Serialize;
use serde_json::json;

use super::print_list;
use crate::context::Context;

#[derive(Debug, Subcommand)]
pub enum CatalogCommand {
    /// List the catalogs in the order they are tried, and whether they work.
    Providers,
    /// Search for releases.
    Search {
        album: String,
        #[arg(long, value_name = "NAME")]
        artist: Option<String>,
        /// Catalog to search; the first available one if omitted.
        #[arg(long, value_name = "NAME")]
        provider: Option<String>,
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(1..=100))]
        limit: u32,
    },
    /// Add a release with its tracks to the library, or update it.
    Import {
        /// Such as deezer:302127, or only the id with --provider.
        #[arg(value_name = "PROVIDER:ID")]
        release: String,
        #[arg(long, value_name = "NAME")]
        provider: Option<String>,
    },
}

pub async fn run(command: CatalogCommand, context: &Context) -> Result<()> {
    let chain = ProviderChain::from_config(&context.config);
    match command {
        CatalogCommand::Providers => print_list(context, &chain.status(), status_line),
        CatalogCommand::Search {
            album,
            artist,
            provider,
            limit,
        } => {
            let query = CatalogSearchQuery {
                album,
                artist,
                limit,
            };
            search(&chain, provider.as_deref(), &query, context).await
        }
        CatalogCommand::Import { release, provider } => {
            let (provider, id) = chain.resolve(provider.as_deref(), &release)?;
            import(provider, &id, context).await
        }
    }
}

fn status_line(status: &ProviderStatus) -> String {
    let state = match (status.available, status.enabled) {
        (true, _) => "available",
        (false, true) => "unavailable",
        (false, false) => "not used",
    };
    let reason = status.reason.as_ref();
    let reason = reason.map_or_else(String::new, |reason| format!(" ({reason})"));
    format!("{}: {state}{reason}", status.name)
}

/// A search result that can be passed on to `catalog import`.
#[derive(Serialize)]
struct Hit {
    provider: String,
    #[serde(flatten)]
    release: CatalogReleaseSummary,
}

async fn search(
    chain: &ProviderChain,
    provider: Option<&str>,
    query: &CatalogSearchQuery,
    context: &Context,
) -> Result<()> {
    let provider = match provider {
        Some(name) => chain.get(name)?,
        None => match chain.providers().next() {
            Some(first) => first,
            None => bail!("no catalog is available; see `dsot catalog providers`"),
        },
    };
    let found = provider.search_releases(query).await?;
    let hits = found.into_iter().map(|release| Hit {
        provider: provider.name().to_string(),
        release,
    });
    print_list(context, &hits.collect::<Vec<_>>(), hit_line)
}

fn hit_line(hit: &Hit) -> String {
    let release = &hit.release;
    let artist = release.artist.as_ref();
    let artist = artist.map_or_else(String::new, |name| format!("{name} - "));
    let count = release.track_count.map(|count| format!("{count} tracks"));
    let details: Vec<_> = release
        .release_date
        .clone()
        .into_iter()
        .chain(count)
        .collect();
    let details = match details.as_slice() {
        [] => String::new(),
        some => format!(" ({})", some.join(", ")),
    };
    let (provider, id) = (&hit.provider, &release.external_id);
    format!("{provider}:{id}  {artist}{}{details}", release.title)
}

async fn import(provider: &dyn CatalogProvider, id: &str, context: &Context) -> Result<()> {
    let release = provider.lookup_release(id).await?;
    let name = provider.name();
    let mut store = context.open_store()?;
    let saved = save_catalog_release(&mut store.library(), name, &release)?;
    let report = json!({
        "provider": name,
        "external_id": release.external_id,
        "artist": saved.artist,
        "release_group": saved.release_group,
        "release": saved.release,
        "track_count": saved.tracks.len(),
    });
    context.output.emit(&report, || {
        format!(
            "imported {} - {} ({} tracks) from {name}:{}\nrelease {}",
            saved.artist.name,
            saved.release.title,
            saved.tracks.len(),
            release.external_id,
            saved.release.id
        )
    })
}
