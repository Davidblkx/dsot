//! Merges artists, and completes them from online catalogs.

use anyhow::{Result, bail};
use clap::Args;
use dsot_core::catalog::{
    CatalogArtistDetails, CatalogArtistQuery, CatalogProvider, MUSICBRAINZ, ProviderChain,
};
use dsot_core::model::{Artist, EntityId};
use dsot_core::storage::{
    DuplicateArtistGroup, EnrichArtistRequest, ExternalIdInput, MergeArtistsRequest,
};
use serde::Serialize;

use super::super::{non_empty, print_list};
use super::line;
use crate::context::Context;

/// Artists to choose from at each catalog.
const SEARCH_LIMIT: u32 = 10;

#[derive(Debug, Args)]
pub struct EnrichArgs {
    id: EntityId,
    /// Only ask this catalog.
    #[arg(long, value_name = "NAME", conflicts_with = "from")]
    provider: Option<String>,
    /// Use exactly this artist, such as deezer:115.
    #[arg(long, value_name = "PROVIDER:ID")]
    from: Option<String>,
    /// Also replace what the artist has already.
    #[arg(long)]
    overwrite: bool,
    /// Only show what would change.
    #[arg(long)]
    dry_run: bool,
}

/// What was found and what follows from it.
#[derive(Serialize)]
struct Enrichment {
    dry_run: bool,
    /// Where the data is from.
    source: ExternalIdInput,
    changes: EnrichArtistRequest,
    /// As it is after the command.
    artist: Artist,
    aliases_added: usize,
}

pub fn duplicates(context: &Context) -> Result<()> {
    let groups = context.open_store()?.library().duplicate_artist_groups()?;
    print_list(context, &groups, group_lines)
}

fn group_lines(group: &DuplicateArtistGroup) -> String {
    let artists = group.artists.iter().map(|summary| {
        let count = summary.release_count;
        format!("\n  {}  [{count} releases]", line(&summary.artist))
    });
    format!("{}:{}", group.key, artists.collect::<String>())
}

pub fn merge(target_id: EntityId, source_ids: Vec<EntityId>, context: &Context) -> Result<()> {
    let request = MergeArtistsRequest {
        target_id,
        source_ids,
    };
    let report = context.open_store()?.library().merge_artists(&request)?;
    context.output.emit(&report, || {
        format!(
            "merged {} artists into {}\nmoved {} release groups, {} recordings, {} external \
             ids and {} contributions, and added {} aliases",
            report.merged_count,
            line(&report.target),
            report.release_groups_moved,
            report.recordings_moved,
            report.external_ids_moved,
            report.contributions_moved,
            report.aliases_added
        )
    })
}

pub async fn enrich(args: EnrichArgs, context: &Context) -> Result<()> {
    let mut store = context.open_store()?;
    let artist: Artist = store.library().require(args.id)?;
    let chain = ProviderChain::from_config(&context.config);
    let found = match &args.from {
        Some(reference) => {
            let (provider, id) = chain.resolve(None, reference)?;
            provider.lookup_artist(&id).await?
        }
        None => find(&chain, args.provider.as_deref(), &artist).await?,
    };
    let source = ExternalIdInput {
        provider: found.provider.clone(),
        external_id: found.external_id.clone(),
    };
    let changes = proposal(&artist, found, args.overwrite);
    let (artist, aliases_added) = if args.dry_run {
        (artist, 0)
    } else {
        let report = store.library().enrich_artist(args.id, &changes)?;
        (report.artist, report.aliases_added)
    };
    let result = Enrichment {
        dry_run: args.dry_run,
        source,
        changes,
        artist,
        aliases_added,
    };
    context.output.emit(&result, || describe(&result))
}

/// The artist that is meant, if that is beyond doubt.
async fn find(
    chain: &ProviderChain,
    provider: Option<&str>,
    artist: &Artist,
) -> Result<CatalogArtistDetails> {
    let providers: Vec<&dyn CatalogProvider> = match provider {
        Some(name) => vec![chain.get(name)?],
        None => chain.providers().collect(),
    };
    if providers.is_empty() {
        bail!("no catalog is available; see `dsot catalog providers`");
    }
    let query = CatalogArtistQuery {
        name: artist.name.clone(),
        limit: SEARCH_LIMIT,
    };
    let (mut others, mut problems) = (Vec::new(), Vec::new());
    for provider in providers {
        if let Some(mbid) = artist.mbid.filter(|_| provider.name() == MUSICBRAINZ) {
            return Ok(provider.lookup_artist(&mbid.to_string()).await?);
        }
        let found = match provider.search_artists(&query).await {
            Ok(found) => found,
            Err(error) => {
                problems.push(format!("\n{error}"));
                continue;
            }
        };
        let wanted = artist.name.to_lowercase();
        let same: Vec<_> = found
            .iter()
            .filter(|found| found.name.to_lowercase() == wanted)
            .collect();
        if let [only] = same.as_slice() {
            return Ok(provider.lookup_artist(&only.external_id).await?);
        }
        others.extend(found.iter().map(|found| {
            let note = found.disambiguation.as_ref();
            let note = note.map_or_else(String::new, |note| format!(" ({note})"));
            format!(
                "{}:{}  {}{note}",
                found.provider, found.external_id, found.name
            )
        }));
    }
    let problems = problems.concat();
    if others.is_empty() {
        bail!("no catalog knows \"{}\"{problems}", artist.name);
    }
    bail!(
        "it is not clear which artist is meant; choose one with --from:\n{}{problems}",
        others.join("\n")
    )
}

/// Fill what is empty, or everything with `overwrite`.
fn proposal(artist: &Artist, found: CatalogArtistDetails, overwrite: bool) -> EnrichArtistRequest {
    let text = |old: &Option<String>, new: Option<String>| {
        let old = old.clone().and_then(non_empty);
        new.filter(|new| old.is_none_or(|old| overwrite && old != *new))
    };
    let name = Some(found.name.clone()).filter(|name| overwrite && *name != artist.name);
    let mut add_aliases = found.aliases;
    if name.is_none() && found.name != artist.name {
        add_aliases.insert(0, found.name);
    }
    EnrichArtistRequest {
        name,
        sort_name: text(&artist.sort_name, found.sort_name),
        disambiguation: text(&artist.disambiguation, found.disambiguation),
        mbid: found.mbid.filter(|new| {
            let old = artist.mbid;
            old.is_none_or(|old| overwrite && old != *new)
        }),
        add_aliases,
        external_id: Some(ExternalIdInput {
            provider: found.provider,
            external_id: found.external_id,
        }),
    }
}

fn describe(result: &Enrichment) -> String {
    let (changes, source) = (&result.changes, &result.source);
    let verb = if result.dry_run { "would use" } else { "used" };
    let header = format!("{verb} {}:{}", source.provider, source.external_id);
    let changes = super::super::fields(&[
        ("Name", changes.name.clone()),
        ("Sort name", changes.sort_name.clone()),
        ("Disambiguation", changes.disambiguation.clone()),
        ("MusicBrainz", changes.mbid.map(|mbid| mbid.to_string())),
        ("Aliases", non_empty(changes.add_aliases.join(", "))),
    ]);
    if changes.is_empty() {
        return format!("{header}\nnothing to change");
    }
    format!("{header}\n{changes}")
}
