use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::{Context as _, Result, anyhow, bail};
use clap::Args;
use dsot_core::DsotError;
use dsot_core::files::{
    Fetched, FileBackend, FileFetcher, LocalStorage, LocalVolumeBackend, MirrorPeer, S3Backend,
    build_s3_backends,
};
use dsot_core::model::{AudioAsset, EntityId, PairedDevice};
use dsot_core::network::LazyNode;
use dsot_core::storage::{LibraryService, SharedStore};

use crate::commands::sync::peer_addr;
use crate::context::Context;

#[derive(Debug, Default, Args)]
pub struct PeerArgs {
    /// Among paired devices, only ask this one (name, endpoint id or entry id).
    #[arg(long, value_name = "DEVICE")]
    peer: Option<String>,
    /// Known address of that device, for networks without address lookup.
    #[arg(long, value_name = "IP:PORT", requires = "peer")]
    addr: Vec<SocketAddr>,
}

#[derive(Debug, Default, Args)]
pub struct SourceArgs {
    #[command(flatten)]
    peer: PeerArgs,
    /// Only download from this S3 backend.
    #[arg(long, value_name = "NAME", conflicts_with = "peer")]
    backend: Option<String>,
}

/// The files of this device and the ways to get more of them. Goes online only
/// if a paired device has to be asked.
pub struct FileSession {
    pub storage: LocalStorage,
    network: Arc<LazyNode>,
}

impl Context {
    pub fn open_files(&self) -> Result<FileSession> {
        let (identity, store) = self.open_device()?;
        let store = SharedStore::new(store);
        let storage = LocalStorage::new(store.clone(), identity.endpoint_id(), &self.config);
        storage.prepare_default_volume()?;
        let network = Arc::new(LazyNode::new(identity, store, self.config.clone()));
        Ok(FileSession { storage, network })
    }
}

impl FileSession {
    /// Go offline, if online.
    pub async fn close(self) -> Result<()> {
        Ok(self.network.shutdown().await?)
    }

    pub fn with_library<R>(
        &self,
        action: impl FnOnce(&mut LibraryService<'_>) -> Result<R>,
    ) -> Result<R> {
        self.storage
            .store()
            .with(|store| Ok(action(&mut store.library())))?
    }

    fn peer(&self, target: &str, addrs: &[SocketAddr]) -> Result<Arc<dyn FileBackend>> {
        let own = self.storage.endpoint_id();
        let device = self.with_library(|library| Ok(library.find_peer(own, target)?))?;
        Ok(self.network.peer(peer_addr(&device, addrs)?))
    }

    /// All paired devices. They are only contacted when needed.
    pub fn mirror_peers(&self) -> Result<Vec<MirrorPeer>> {
        let own = self.storage.endpoint_id();
        let devices: Vec<PairedDevice> = self.with_library(|library| Ok(library.peers(own)?))?;
        let peers = devices.into_iter().map(|device| {
            Ok(MirrorPeer {
                files: self.network.peer(peer_addr(&device, &[])?),
                name: device.name,
            })
        });
        peers.collect()
    }

    /// Every remote source, limited to one paired device if requested.
    pub fn fetcher(&self, args: &PeerArgs) -> Result<FileFetcher> {
        let mut backends = Vec::new();
        if let Some(target) = &args.peer {
            backends.push(self.peer(target, &args.addr)?);
        } else {
            backends.extend(self.mirror_peers()?.into_iter().map(|peer| peer.files));
        }
        for backend in build_s3_backends(self.storage.config())? {
            backends.push(backend);
        }
        Ok(FileFetcher::new(self.storage.clone(), backends))
    }

    fn s3(&self, name: &str) -> Result<S3Backend> {
        let config = self.storage.config().s3.get(name);
        let config = config.with_context(|| self.unknown_storage(name))?;
        Ok(S3Backend::new(name, config.clone())?)
    }

    pub async fn fetch(&self, asset: EntityId, args: &SourceArgs) -> Result<Fetched> {
        let asset: AudioAsset = self.with_library(|library| Ok(library.require(asset)?))?;
        // Named sources are asked even if they never said to have the asset.
        let (source, locator): (Arc<dyn FileBackend>, _) = match (&args.peer.peer, &args.backend) {
            (Some(target), _) => (self.peer(target, &args.peer.addr)?, asset.blake3.clone()),
            (_, Some(name)) => {
                let backend = self.s3(name)?;
                let key = backend.object_key(&asset.blake3)?;
                (Arc::new(backend), key)
            }
            (None, None) => return Ok(self.fetcher(&args.peer)?.fetch(&asset).await?),
        };
        if let Some(copy) = self.storage.resolve(&asset.blake3).await? {
            return Ok(Fetched {
                path: copy.path,
                source: copy.file.volume_name,
                downloaded: false,
            });
        }
        let name = source.name().to_string();
        source.health().await.require(&name)?;
        let cache = self.storage.cache();
        let path = source.download_to_cache(&asset, &locator, &cache).await?;
        Ok(Fetched {
            path,
            source: name,
            downloaded: true,
        })
    }

    /// The storage called `name`, which must accept changes.
    pub fn target(&self, name: &str) -> Result<Box<dyn FileBackend>> {
        let is_local = self.storage.config().local.contains_key(name);
        let target: Box<dyn FileBackend> = if is_local {
            Box::new(LocalVolumeBackend::new(self.storage.clone(), name)?)
        } else {
            Box::new(self.s3(name)?)
        };
        match target.require_managed() {
            Ok(()) => Ok(target),
            Err(error @ DsotError::StorageReadOnly(_)) => {
                let section = if is_local { "local" } else { "s3" };
                bail!(
                    "{error}; to let DSOT change it, set `mode = \"managed\"` \
                     below [storage.{section}.{name}]"
                )
            }
            Err(error) => Err(error.into()),
        }
    }

    fn unknown_storage(&self, name: &str) -> String {
        let config = self.storage.config();
        let known: Vec<_> = config.local.keys().chain(config.s3.keys()).collect();
        let known = known.iter().map(|name| name.as_str()).collect::<Vec<_>>();
        let error = DsotError::BackendNotConfigured(name.to_string());
        anyhow!("{error}; there are: {}", known.join(", ")).to_string()
    }
}
