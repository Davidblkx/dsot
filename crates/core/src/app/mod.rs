//! The running application: everything a user interface can do, as one object.
//!
//! The HTTP API, the desktop app and the mobile bindings are thin adapters of
//! [`App`]. All methods can be called from any task, never block it, and take
//! and return plain data.

mod albums;
mod artists;
mod auto_sync;
mod catalog;
mod composers;
mod config;
mod devices;
mod editions;
mod files;
mod github;
mod inbox;
mod library;
mod library_types;
mod mirror;
mod playback;
mod playlists;
mod queues;
mod storage;
mod tasks;

use std::sync::{Arc, PoisonError, RwLock};

use tokio::sync::{Mutex, Notify, watch};
use tokio::task::JoinHandle;

pub use albums::ReleaseGroupPatch;
pub use artists::{CatalogArtistSearchReport, CatalogArtistSearchRequest};
pub use catalog::{CatalogHit, CatalogSearchReport, CatalogSearchRequest, ProviderProblem};
pub use composers::{ComposerDetails, ComposerInput, ComposerPatch};
pub use config::{ConfigChange, ConfigView};
pub use devices::{DeviceInfo, DeviceList, PairReport};
pub use editions::{
    EditionCandidate, EditionCandidatesReport, MatchConfidence, TrackMatchSuggestion,
    VirtualEditionPreview,
};
pub use files::{FileCopy, FileDetails, FileFilter, FileSummary};
pub use inbox::InboxEntry;
pub use library_types::{
    ArtistDetails, ArtistInput, ArtistPatch, RecordingDetails, RecordingInput, ReleaseDetails,
    ReleaseFilter, ReleaseGroupDetails, ReleaseGroupInput, ReleaseInput, TrackDetails, TrackInput,
};
pub use playlists::{PlaylistInput, PlaylistPatch};
pub use storage::{ImportRequest, OrganizeOutcome, OrganizeRequest, ScanRequest};
pub use tasks::{TaskInfo, TaskKind, TaskStatus};

pub use crate::files::{MirrorReport, MirrorStatus};
pub use crate::network::{NetworkSyncReport, SyncOutcome};
pub use crate::storage::{
    AlbumSummary, ArtistDiscography, ArtistSummary, ComposerSummary, CreateVirtualEditionRequest,
    DuplicateArtistGroup, EnrichArtistReport, EnrichArtistRequest, ExternalIdInput,
    LocalDataSummary, MergeArtistsReport, MergeArtistsRequest, PlaylistDetails,
    PlaylistItemDetails, PlaylistSummary, QueueDetails, QueueItemDetails, QueueStep, QueueSummary,
    StartQueueRequest, VirtualTrackInput,
};

use auto_sync::AutoSyncSettings;
use mirror::Mirror;
use tasks::TaskRegistry;

use crate::catalog::ProviderChain;
use crate::config::{ConfigLoadOptions, ConfigLoadResult, DsotConfig, load};
use crate::error::{DsotError, Result};
use crate::files::LocalStorage;
use crate::network::{DeviceIdentity, DsotNode, open_device};
use crate::storage::{LibraryService, SharedStore};

/// Cheap to clone; all clones are the same application.
#[derive(Clone)]
pub struct App(Arc<Inner>);

struct Inner {
    identity: DeviceIdentity,
    store: SharedStore,
    sources: ConfigLoadOptions,
    state: RwLock<State>,
    /// Held while the configuration changes.
    editing: Mutex<()>,
    /// Held by whatever goes through many files, so that only one does.
    working: Arc<Mutex<()>>,
    /// Held while this device syncs with others by its own initiative.
    syncing: Mutex<()>,
    auto_sync: watch::Sender<AutoSyncSettings>,
    /// Something in a queue changed, which other devices should know soon.
    queue_changes: Arc<Notify>,
    mirror: Mirror,
    tasks: TaskRegistry,
    online: tokio::sync::RwLock<Option<Online>>,
}

struct Online {
    node: Arc<DsotNode>,
    auto_sync: JoinHandle<()>,
    auto_mirror: JoinHandle<()>,
}

/// What follows from the configuration.
#[derive(Clone)]
struct State {
    /// Used since the start. Some settings only change by a restart.
    started_with: Arc<DsotConfig>,
    current: Arc<ConfigLoadResult>,
    storage: LocalStorage,
    catalogs: ProviderChain,
}

impl App {
    /// Load the configuration and open the data directory. Networking stays
    /// off until [`Self::start_network`].
    pub fn open(sources: ConfigLoadOptions) -> Result<Self> {
        let loaded = load(&sources)?;
        let catalogs = ProviderChain::from_config(&loaded.config);
        Self::open_with(sources, loaded, catalogs)
    }

    /// Like [`Self::open`] with other catalogs than the configured ones.
    pub fn open_with_catalogs(sources: ConfigLoadOptions, catalogs: ProviderChain) -> Result<Self> {
        let loaded = load(&sources)?;
        Self::open_with(sources, loaded, catalogs)
    }

    fn open_with(
        sources: ConfigLoadOptions,
        loaded: ConfigLoadResult,
        catalogs: ProviderChain,
    ) -> Result<Self> {
        let (identity, store) = open_device(&loaded.config.data_dir)?;
        let store = SharedStore::new(store);
        let auto_sync = AutoSyncSettings::from(&loaded.config.network);
        let storage = LocalStorage::new(store.clone(), identity.endpoint_id(), &loaded.config);
        storage.prepare_default_volume()?;
        Ok(Self(Arc::new(Inner {
            identity,
            store,
            sources,
            state: RwLock::new(State {
                started_with: Arc::new(loaded.config.clone()),
                current: Arc::new(loaded),
                storage,
                catalogs,
            }),
            editing: Mutex::default(),
            working: Arc::default(),
            syncing: Mutex::default(),
            auto_sync: watch::Sender::new(auto_sync),
            queue_changes: Arc::default(),
            mirror: Mirror::default(),
            tasks: TaskRegistry::default(),
            online: tokio::sync::RwLock::default(),
        })))
    }

    fn state(&self) -> State {
        let state = self.0.state.read();
        state.unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The configuration as of now, which may be newer than what the network
    /// runs with.
    pub fn config(&self) -> DsotConfig {
        self.state().current.config.clone()
    }

    /// The configuration this application was started with.
    pub fn started_with(&self) -> Arc<DsotConfig> {
        self.state().started_with
    }

    /// Run something on the library that needs no data from outside.
    async fn library<R: Send + 'static>(
        &self,
        action: impl FnOnce(&mut LibraryService<'_>) -> Result<R> + Send + 'static,
    ) -> Result<R> {
        let store = &self.0.store;
        store
            .with_async(move |store| action(&mut store.library()))
            .await
    }

    /// Wait for the running job, then do this one. It is finished even if
    /// nobody waits for the result any more.
    async fn job<R: Send + 'static>(
        &self,
        job: impl Future<Output = Result<R>> + Send + 'static,
    ) -> Result<R> {
        let working = self.0.working.clone().lock_owned().await;
        let task = tokio::spawn(async move {
            let _working = working;
            job.await
        });
        task.await.map_err(aborted)?
    }

    /// Like [`Self::job`] for code that blocks.
    async fn blocking_job<R: Send + 'static>(
        &self,
        job: impl FnOnce() -> Result<R> + Send + 'static,
    ) -> Result<R> {
        self.job(async { tokio::task::spawn_blocking(job).await.map_err(aborted)? })
            .await
    }

    /// Connect to the other devices, unless connected already, and keep in
    /// sync with them.
    pub async fn start_network(&self) -> Result<Arc<DsotNode>> {
        let mut online = self.0.online.write().await;
        if let Some(online) = &*online {
            return Ok(online.node.clone());
        }
        let mut config = self.config();
        if !config.network.enabled {
            return Err(DsotError::Offline(
                "networking is disabled; set `network.enabled = true` in the configuration"
                    .to_string(),
            ));
        }
        config
            .data_dir
            .clone_from(&self.state().started_with.data_dir);
        let store = self.0.store.clone();
        let node = Arc::new(DsotNode::start(&self.0.identity, store, &config).await?);
        let store = &self.0.store;
        let changes = store.with_async(|store| Ok(store.local_changes()));
        let auto_sync = self.auto_sync(&node, changes.await?);
        let result = node.clone();
        let auto_mirror = self.auto_mirror(&node);
        *online = Some(Online {
            node,
            auto_sync,
            auto_mirror,
        });
        Ok(result)
    }

    pub async fn stop_network(&self) -> Result<()> {
        // Requests that are still running keep their node until they are done.
        let online = self.0.online.write().await.take();
        let Some(online) = online else {
            return Ok(());
        };
        for task in [online.auto_sync, online.auto_mirror] {
            task.abort();
            let _ = task.await; // it was cancelled
        }
        let _paused = self.0.mirror.pause().await;
        online.node.shutdown().await
    }

    /// The node, if connected.
    async fn node(&self) -> Option<Arc<DsotNode>> {
        let online = self.0.online.read().await;
        online.as_ref().map(|online| online.node.clone())
    }
}

fn aborted(error: tokio::task::JoinError) -> DsotError {
    DsotError::Aborted(error.to_string())
}

/// Text that must not be blank.
fn required(what: &str, text: &str) -> Result<String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(DsotError::InvalidInput(format!("{what} must not be empty")));
    }
    Ok(text.to_string())
}

/// Blank text means that there is none.
fn optional(text: Option<String>) -> Option<String> {
    let text = text?.trim().to_string();
    (!text.is_empty()).then_some(text)
}
