//! Writes a patch into a document, section by section.

use super::document::{Document, Section};
use super::patch::{
    CatalogPatch, ConfigPatch, GitHubPatch, HttpPatch, LocalVolumePatch, NetworkPatch,
    PlaybackPatch, S3BackendPatch, StoragePatch,
};
use crate::error::{DsotError, Result};

pub(super) fn apply(document: &mut Document, patch: &ConfigPatch) -> Result<()> {
    document
        .section(&[])?
        .set("data_dir", patch.data_dir.as_ref())?;
    if let Some(device) = &patch.device {
        let mut section = document.section(&["device"])?;
        section.set("name", device.name.as_ref())?;
    }
    if let Some(log) = &patch.log {
        let mut section = document.section(&["log"])?;
        section.set("level", log.level.as_ref())?;
        section.set_or_clear("file", log.file.as_ref())?;
    }
    if let Some(network) = &patch.network {
        apply_network(&mut document.section(&["network"])?, network)?;
    }
    if let Some(musicbrainz) = &patch.musicbrainz {
        let mut section = document.section(&["musicbrainz"])?;
        section.set_or_clear("contact", musicbrainz.contact.as_ref())?;
        section.set_or_clear("base_url", musicbrainz.base_url.as_ref())?;
    }
    if let Some(catalog) = &patch.catalog {
        apply_catalog(document, catalog)?;
    }
    if let Some(storage) = &patch.storage {
        apply_storage(document, storage)?;
    }
    if let Some(http) = &patch.http {
        apply_http(&mut document.section(&["http"])?, http)?;
    }
    if let Some(github) = &patch.github {
        apply_github(&mut document.section(&["github"])?, github)?;
    }
    if let Some(playback) = &patch.playback {
        apply_playback(&mut document.section(&["playback"])?, playback)?;
    }
    Ok(())
}

fn apply_network(section: &mut Section<'_>, patch: &NetworkPatch) -> Result<()> {
    section.set("enabled", patch.enabled.as_ref())?;
    section.set("lazy", patch.lazy.as_ref())?;
    section.set("headless", patch.headless.as_ref())?;
    section.set("relay_enabled", patch.relay_enabled.as_ref())?;
    section.set("relay_urls", patch.relay_urls.as_ref())?;
    section.set("peer_priority", patch.peer_priority.as_ref())?;
    section.set("auto_sync_on_start", patch.auto_sync_on_start.as_ref())?;
    let interval = patch.auto_sync_interval_secs.as_ref();
    section.set("auto_sync_interval_secs", interval)?;
    let debounce = patch.auto_sync_debounce_secs.as_ref();
    section.set("auto_sync_debounce_secs", debounce)
}

fn apply_http(section: &mut Section<'_>, patch: &HttpPatch) -> Result<()> {
    section.set("enabled", patch.enabled.as_ref())?;
    section.set("bind", patch.bind.as_ref())?;
    section.set("auth_required", patch.auth_required.as_ref())?;
    section.set("secure_cookies", patch.secure_cookies.as_ref())?;
    section.set_or_clear("web_dir", patch.web_dir.as_ref())?;
    section.set_or_clear("web_release_url", patch.web_release_url.as_ref())
}

fn apply_github(section: &mut Section<'_>, patch: &GitHubPatch) -> Result<()> {
    section.set_secret("token", patch.token.as_ref())?;
    section.set("repo", patch.repo.as_ref())?;
    section.set("default_labels", patch.default_labels.as_ref())?;
    section.set_or_clear("base_url", patch.base_url.as_ref())
}

fn apply_playback(section: &mut Section<'_>, patch: &PlaybackPatch) -> Result<()> {
    let duration = patch.queue_prune_min_duration_secs.as_ref();
    section.set("queue_prune_min_duration_secs", duration)?;
    let tracks = patch.queue_prune_min_tracks.as_ref();
    section.set("queue_prune_min_tracks", tracks)?;
    section.set("queue_max_saved", patch.queue_max_saved.as_ref())
}

fn apply_catalog(document: &mut Document, patch: &CatalogPatch) -> Result<()> {
    document
        .section(&["catalog"])?
        .set("providers", patch.providers.as_ref())?;
    if let Some(deezer) = &patch.deezer {
        let mut section = document.section(&["catalog", "deezer"])?;
        section.set("enabled", deezer.enabled.as_ref())?;
        section.set_or_clear("base_url", deezer.base_url.as_ref())?;
    }
    if let Some(discogs) = &patch.discogs {
        let mut section = document.section(&["catalog", "discogs"])?;
        section.set("enabled", discogs.enabled.as_ref())?;
        section.set_secret("token", discogs.token.as_ref())?;
        section.set_or_clear("base_url", discogs.base_url.as_ref())?;
    }
    Ok(())
}

fn apply_storage(document: &mut Document, patch: &StoragePatch) -> Result<()> {
    let mut section = document.section(&["storage"])?;
    section.set("cache_max_bytes", patch.cache_max_bytes.as_ref())?;
    section.set("cache_priority", patch.cache_priority.as_ref())?;
    let concurrent = patch.mirror_max_concurrent.as_ref();
    section.set("mirror_max_concurrent", concurrent)?;
    let speed = patch.mirror_max_bytes_per_sec.as_ref();
    section.set("mirror_max_bytes_per_sec", speed)?;
    // Removed first, so that a storage can be replaced by one of another kind.
    for (kind, names) in [("local", &patch.remove_local), ("s3", &patch.remove_s3)] {
        for name in names {
            if !document.section(&["storage", kind])?.remove_table(name) {
                return Err(DsotError::BackendNotConfigured(name.clone()));
            }
        }
    }
    for (name, volume) in &patch.local {
        apply_volume(&mut document.storage("local", name)?, volume)?;
    }
    for (name, backend) in &patch.s3 {
        apply_backend(&mut document.storage("s3", name)?, backend)?;
    }
    Ok(())
}

fn apply_volume(section: &mut Section<'_>, patch: &LocalVolumePatch) -> Result<()> {
    section.set("path", patch.path.as_ref())?;
    section.set("priority", patch.priority.as_ref())?;
    section.set("mode", patch.mode.as_ref())?;
    section.set("layout", patch.layout.as_ref())?;
    section.set("advertise_to_peers", patch.advertise_to_peers.as_ref())?;
    section.set("no_metadata", patch.no_metadata.as_ref())?;
    section.set("auto_mirror", patch.auto_mirror.as_ref())
}

fn apply_backend(section: &mut Section<'_>, patch: &S3BackendPatch) -> Result<()> {
    section.set("bucket", patch.bucket.as_ref())?;
    section.set("region", patch.region.as_ref())?;
    section.set_or_clear("endpoint", patch.endpoint.as_ref())?;
    section.set_or_clear("prefix", patch.prefix.as_ref())?;
    section.set("priority", patch.priority.as_ref())?;
    section.set("mode", patch.mode.as_ref())?;
    section.set("path_style", patch.path_style.as_ref())?;
    section.set("no_metadata", patch.no_metadata.as_ref())?;
    section.set("auto_mirror", patch.auto_mirror.as_ref())?;
    section.set_secret("access_key_id", patch.access_key_id.as_ref())?;
    section.set_secret("secret_access_key", patch.secret_access_key.as_ref())
}
