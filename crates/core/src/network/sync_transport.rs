//! Sync sessions over Iroh connections.

use std::time::Duration;

use iroh::endpoint::{Connection, RecvStream, SendStream};
use iroh::protocol::{AcceptError, ProtocolHandler};
use tokio::time::timeout;

use super::auth::{CLOSE_OK, PeerGuard, was_rejected};
use super::framing::{MAX_FRAME_BYTES, recv_frame, send_frame};
use super::{NodeEvent, network_error};
use crate::error::{DsotError, Result};
use crate::storage::SharedStore;
use crate::sync::{SyncChannel, SyncMessage, SyncSession, SyncStats};

pub const SYNC_ALPN: &[u8] = b"/dsot/sync/1";

/// Longest silence tolerated from a peer in the middle of a session.
const IDLE_TIMEOUT: Duration = Duration::from_secs(60);
/// Time allowed for the peer to acknowledge the end of a session.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);

/// [`SyncChannel`] over one bidirectional QUIC stream.
#[derive(Debug)]
pub struct IrohSyncChannel {
    send: SendStream,
    recv: RecvStream,
}

impl IrohSyncChannel {
    pub const fn new(send: SendStream, recv: RecvStream) -> Self {
        Self { send, recv }
    }
}

impl SyncChannel for IrohSyncChannel {
    async fn send(&mut self, message: SyncMessage) -> Result<()> {
        timeout(IDLE_TIMEOUT, send_frame(&mut self.send, &message))
            .await
            .map_err(|_| DsotError::Network("peer stopped reading".to_string()))?
    }

    async fn recv(&mut self) -> Result<SyncMessage> {
        timeout(IDLE_TIMEOUT, recv_frame(&mut self.recv, MAX_FRAME_BYTES))
            .await
            .map_err(|_| DsotError::Network("peer stopped responding".to_string()))?
    }
}

/// Run the initiating side of a session.
pub(super) async fn initiate(store: SharedStore, connection: &Connection) -> Result<SyncStats> {
    let result = async {
        let (send, recv) = connection.open_bi().await.map_err(network_error)?;
        let mut channel = IrohSyncChannel::new(send, recv);
        let stats = SyncSession::new(store).initiate(&mut channel).await?;
        finish(&mut channel, connection).await;
        Ok(stats)
    }
    .await;
    let rejected = was_rejected(connection);
    connection.close(CLOSE_OK, b"done");
    if rejected {
        let peer = connection.remote_id().to_string();
        return Err(DsotError::UnauthorizedPeer(peer));
    }
    result
}

/// Flush the last message and wait for the peer to close the connection, which
/// would otherwise discard data still in flight.
async fn finish(channel: &mut IrohSyncChannel, connection: &Connection) {
    if channel.send.finish().is_ok() && timeout(CLOSE_TIMEOUT, connection.closed()).await.is_err() {
        log::debug!("peer did not close the connection in time");
    }
}

/// Accepts sync sessions from paired devices only.
#[derive(Debug, Clone)]
pub(super) struct SyncProtocolHandler {
    pub(super) guard: PeerGuard,
}

impl SyncProtocolHandler {
    async fn serve(&self, connection: &Connection) -> Result<SyncStats> {
        let (send, recv) = connection.accept_bi().await.map_err(network_error)?;
        let mut channel = IrohSyncChannel::new(send, recv);
        let result = SyncSession::new(self.guard.store.clone())
            .accept(&mut channel)
            .await;
        if result.is_err() {
            finish(&mut channel, connection).await;
        }
        result
    }
}

impl ProtocolHandler for SyncProtocolHandler {
    async fn accept(&self, connection: Connection) -> std::result::Result<(), AcceptError> {
        let peer = connection.remote_id().to_string();
        let admitted = self.guard.admit(&connection).await;
        if !admitted.map_err(AcceptError::from_err)? {
            return Ok(());
        }
        let result = self.serve(&connection).await;
        if result.is_ok() {
            let seen = self.guard.store.with_async({
                let peer = peer.clone();
                move |store| store.library().touch_device(&peer)
            });
            seen.await.map_err(AcceptError::from_err)?;
        }
        connection.close(CLOSE_OK, b"done");
        let event = match result {
            Ok(stats) => {
                log::info!("synced with {peer}: {stats:?}");
                NodeEvent::SyncCompleted { peer, stats }
            }
            Err(error) => {
                log::warn!("sync with {peer} failed: {error}");
                NodeEvent::SyncFailed {
                    peer,
                    error: error.to_string(),
                }
            }
        };
        let _ = self.guard.events.send(event); // nobody listening is fine
        Ok(())
    }
}
