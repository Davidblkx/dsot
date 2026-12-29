//! Transfer of audio files between paired devices with `iroh-blobs`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use bao_tree::io::BaoContentItem;
use iroh::endpoint::Connection;
use iroh::protocol::{AcceptError, ProtocolHandler};
use iroh::{Endpoint, EndpointAddr};
use iroh_blobs::Hash;
use iroh_blobs::api::Store;
use iroh_blobs::get::GetError;
use iroh_blobs::get::request::{GetBlobItem, get_blob, get_verified_size};
use iroh_blobs::protocol::ERR_INTERNAL;
use iroh_blobs::provider::events::EventSender as BlobEvents;
use iroh_blobs::provider::{StreamPair, handle_stream};
use n0_future::StreamExt;
use tokio::sync::Mutex;
use tokio::time::timeout;

use super::auth::{CLOSE_OK, PeerGuard, was_rejected};
use super::{blob_store, connect, network_error};
use crate::config::StorageMode;
use crate::error::{DsotError, Result};
use crate::files::{BlobCache, BoxFuture, FileBackend, LocalStorage, StorageHealth};
use crate::model::{AudioAsset, BackendKind};

pub const BLOBS_ALPN: &[u8] = iroh_blobs::ALPN;

/// Shorter than for syncing, as there may be other sources to try.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Longest silence during a download. The peer first reads the whole file.
const IDLE_TIMEOUT: Duration = Duration::from_secs(120);

/// Serves the files of this device to paired devices.
#[derive(Debug, Clone)]
pub(super) struct BlobProtocolHandler {
    guard: PeerGuard,
    store: Store,
}

impl BlobProtocolHandler {
    pub(super) fn new(guard: PeerGuard, storage: LocalStorage) -> Self {
        Self {
            guard,
            store: blob_store::spawn(storage),
        }
    }

    async fn admit(&self, connection: &Connection) -> std::result::Result<bool, AcceptError> {
        let admitted = self.guard.admit(connection).await;
        admitted.map_err(AcceptError::from_err)
    }
}

impl ProtocolHandler for BlobProtocolHandler {
    async fn accept(&self, connection: Connection) -> std::result::Result<(), AcceptError> {
        if !self.admit(&connection).await? {
            return Ok(());
        }
        // The default events refuse requests to write or observe.
        while let Ok(stream) = StreamPair::accept(&connection, BlobEvents::DEFAULT).await {
            // The device may have been removed while connected.
            if !self.admit(&connection).await? {
                return Ok(());
            }
            tokio::spawn(handle_stream(stream, self.store.clone()));
        }
        Ok(())
    }
}

/// The files of one paired device. Always read-only: every device decides
/// itself what it stores.
#[derive(Debug)]
pub struct IrohPeerBackend {
    endpoint: Endpoint,
    addr: EndpointAddr,
    name: String,
    priority: u16,
    /// Reused between downloads.
    connection: Mutex<Option<Connection>>,
}

impl IrohPeerBackend {
    pub(super) fn new(endpoint: Endpoint, addr: EndpointAddr, priority: u16) -> Self {
        Self {
            endpoint,
            name: addr.id.to_string(),
            addr,
            priority,
            connection: Mutex::default(),
        }
    }

    async fn connection(&self) -> Result<Connection> {
        let mut current = self.connection.lock().await;
        if let Some(connection) = current.as_ref().filter(|c| c.close_reason().is_none()) {
            return Ok(connection.clone());
        }
        let addr = self.addr.clone();
        let connection = connect(&self.endpoint, addr, BLOBS_ALPN, CONNECT_TIMEOUT).await?;
        *current = Some(connection.clone());
        Ok(connection)
    }

    async fn download(&self, asset: &AudioAsset, cache: &BlobCache) -> Result<PathBuf> {
        let hash = parse_hash(&asset.blake3)?;
        let connection = self.connection().await?;
        let mut writer = cache.writer(&asset.blake3, asset.byte_size).await?;
        let mut items = get_blob(connection.clone(), hash);
        loop {
            let item = timeout(IDLE_TIMEOUT, items.next())
                .await
                .map_err(|_| DsotError::Network("the device stopped sending".to_string()))?;
            match item {
                Some(GetBlobItem::Item(BaoContentItem::Leaf(leaf))) => {
                    writer.write(&leaf.data).await?;
                }
                Some(GetBlobItem::Item(BaoContentItem::Parent(_))) => {}
                Some(GetBlobItem::Done(_)) => return writer.finish().await,
                Some(GetBlobItem::Error(error)) => {
                    return Err(self.explain(&connection, &asset.blake3, &error));
                }
                None => return Err(DsotError::Network("the download was cut off".to_string())),
            }
        }
    }

    async fn has(&self, blake3: &str) -> Result<bool> {
        let hash = parse_hash(blake3)?;
        let connection = self.connection().await?;
        let size = timeout(IDLE_TIMEOUT, get_verified_size(&connection, &hash))
            .await
            .map_err(|_| DsotError::Network("the device stopped responding".to_string()))?;
        match size.map_err(|error| self.explain(&connection, blake3, &error)) {
            Ok(_) => Ok(true),
            Err(DsotError::BlobNotAvailable { .. }) => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn explain(&self, connection: &Connection, blake3: &str, error: &GetError) -> DsotError {
        if was_rejected(connection) {
            return DsotError::UnauthorizedPeer(self.name.clone());
        }
        // Sent when the store of the peer cannot provide the content.
        if error.iroh_error_code() == Some(ERR_INTERNAL) {
            return DsotError::BlobNotAvailable {
                blake3: blake3.to_string(),
                reason: format!("device {} cannot provide it right now", self.name),
            };
        }
        network_error(error)
    }

    fn read_only<T: Send + 'static>(&self) -> BoxFuture<'_, Result<T>> {
        let error = DsotError::StorageReadOnly(self.name.clone());
        Box::pin(std::future::ready(Err(error)))
    }
}

impl Drop for IrohPeerBackend {
    fn drop(&mut self) {
        if let Some(connection) = self.connection.get_mut().take() {
            connection.close(CLOSE_OK, b"done");
        }
    }
}

fn parse_hash(blake3: &str) -> Result<Hash> {
    let invalid = || DsotError::InvalidHash(blake3.to_string());
    blake3.parse().map_err(|_| invalid())
}

impl FileBackend for IrohPeerBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::Peer
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn priority(&self) -> u16 {
        self.priority
    }

    fn mode(&self) -> StorageMode {
        StorageMode::ReadOnly
    }

    fn health(&self) -> BoxFuture<'_, StorageHealth> {
        Box::pin(async {
            match self.connection().await {
                Ok(_) => StorageHealth::Available,
                Err(error) => StorageHealth::unavailable(error.to_string()),
            }
        })
    }

    fn exists<'a>(&'a self, locator: &'a str) -> BoxFuture<'a, Result<bool>> {
        Box::pin(self.has(locator))
    }

    fn download_to_cache<'a>(
        &'a self,
        asset: &'a AudioAsset,
        _locator: &'a str,
        cache: &'a BlobCache,
    ) -> BoxFuture<'a, Result<PathBuf>> {
        Box::pin(self.download(asset, cache))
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
