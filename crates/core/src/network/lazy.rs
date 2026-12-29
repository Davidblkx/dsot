//! A node that goes online only when a peer is really needed.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::sync::OnceCell;

use super::{DeviceIdentity, DsotNode, EndpointAddr, IrohPeerBackend};
use crate::config::{DsotConfig, StorageMode};
use crate::error::{DsotError, Result};
use crate::files::{BlobCache, BoxFuture, FileBackend, StorageHealth};
use crate::model::{AudioAsset, BackendKind};
use crate::storage::SharedStore;

/// Fetching a file that is on this device or in the cloud does not have to
/// bring up an endpoint. Peers of a `LazyNode` start it on first use.
#[derive(Debug)]
pub struct LazyNode {
    identity: DeviceIdentity,
    store: SharedStore,
    config: DsotConfig,
    node: OnceCell<DsotNode>,
}

impl LazyNode {
    pub fn new(identity: DeviceIdentity, store: SharedStore, config: DsotConfig) -> Self {
        Self {
            identity,
            store,
            config,
            node: OnceCell::new(),
        }
    }

    /// The files of a paired device.
    pub fn peer(self: &Arc<Self>, addr: EndpointAddr) -> Arc<dyn FileBackend> {
        Arc::new(LazyPeer {
            network: self.clone(),
            name: addr.id.to_string(),
            addr,
            backend: OnceCell::new(),
        })
    }

    pub fn is_started(&self) -> bool {
        self.node.initialized()
    }

    /// Stop the node if it was started.
    pub async fn shutdown(&self) -> Result<()> {
        match self.node.get() {
            Some(node) => node.shutdown().await,
            None => Ok(()),
        }
    }

    async fn node(&self) -> Result<&DsotNode> {
        if !self.config.network.enabled {
            return Err(DsotError::Network("networking is disabled".to_string()));
        }
        let start = || DsotNode::start(&self.identity, self.store.clone(), &self.config);
        self.node.get_or_try_init(start).await
    }
}

#[derive(Debug)]
struct LazyPeer {
    network: Arc<LazyNode>,
    name: String,
    addr: EndpointAddr,
    backend: OnceCell<IrohPeerBackend>,
}

impl LazyPeer {
    async fn backend(&self) -> Result<&IrohPeerBackend> {
        let connect = || async {
            let node = self.network.node().await?;
            Ok(node.peer_backend(self.addr.clone()))
        };
        self.backend.get_or_try_init(connect).await
    }

    fn read_only<T: Send + 'static>(&self) -> BoxFuture<'_, Result<T>> {
        let error = DsotError::StorageReadOnly(self.name.clone());
        Box::pin(std::future::ready(Err(error)))
    }
}

impl FileBackend for LazyPeer {
    fn kind(&self) -> BackendKind {
        BackendKind::Peer
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn priority(&self) -> u16 {
        self.network.config.network.peer_priority
    }

    fn mode(&self) -> StorageMode {
        StorageMode::ReadOnly
    }

    fn health(&self) -> BoxFuture<'_, StorageHealth> {
        Box::pin(async {
            match self.backend().await {
                Ok(backend) => backend.health().await,
                Err(error) => StorageHealth::unavailable(error.to_string()),
            }
        })
    }

    fn exists<'a>(&'a self, locator: &'a str) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move { self.backend().await?.exists(locator).await })
    }

    fn download_to_cache<'a>(
        &'a self,
        asset: &'a AudioAsset,
        locator: &'a str,
        cache: &'a BlobCache,
    ) -> BoxFuture<'a, Result<PathBuf>> {
        Box::pin(async move {
            let backend = self.backend().await?;
            backend.download_to_cache(asset, locator, cache).await
        })
    }

    fn upload_from_path<'a>(
        &'a self,
        _asset: &'a AudioAsset,
        _path: &'a Path,
    ) -> BoxFuture<'a, Result<String>> {
        self.read_only()
    }

    fn delete<'a>(&'a self, _locator: &'a str) -> BoxFuture<'a, Result<()>> {
        self.read_only()
    }
}
