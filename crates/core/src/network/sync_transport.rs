//! Sync sessions over Iroh connections.

use std::time::Duration;

use iroh::endpoint::{Connection, ConnectionError, RecvStream, SendStream, VarInt};
use iroh::protocol::{AcceptError, ProtocolHandler};
use tokio::time::timeout;

use super::framing::{MAX_FRAME_BYTES, recv_frame, send_frame};
use super::{EventSender, NodeEvent, network_error};
use crate::error::{DsotError, Result};
use crate::storage::SharedStore;
use crate::sync::{SyncChannel, SyncMessage, SyncSession, SyncStats};

pub const SYNC_ALPN: &[u8] = b"/dsot/sync/1";

/// Application close codes.
pub(super) const CLOSE_OK: VarInt = VarInt::from_u32(0);
const CLOSE_UNAUTHORIZED: VarInt = VarInt::from_u32(401);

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
    let rejected = matches!(
        connection.close_reason(),
        Some(ConnectionError::ApplicationClosed(close)) if close.error_code == CLOSE_UNAUTHORIZED
    );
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
    pub(super) store: SharedStore,
    pub(super) events: EventSender,
}

impl SyncProtocolHandler {
    async fn is_paired(&self, endpoint_id: String) -> Result<bool> {
        self.store
            .with_async(move |store| Ok(!store.library().devices_by_endpoint(&endpoint_id)?.is_empty()))
            .await
    }

    async fn serve(&self, connection: &Connection) -> Result<SyncStats> {
        let (send, recv) = connection.accept_bi().await.map_err(network_error)?;
        let mut channel = IrohSyncChannel::new(send, recv);
        let result = SyncSession::new(self.store.clone())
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
        if !self.is_paired(peer.clone()).await.map_err(AcceptError::from_err)? {
            log::warn!("rejected sync from unpaired device {peer}");
            connection.close(CLOSE_UNAUTHORIZED, b"not paired");
            let _ = self.events.send(NodeEvent::PeerRejected { peer });
            return Ok(());
        }
        let result = self.serve(&connection).await;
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
        let _ = self.events.send(event); // nobody listening is fine
        Ok(())
    }
}
