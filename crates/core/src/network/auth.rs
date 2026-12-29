//! Admits paired devices only.

use iroh::endpoint::{Connection, ConnectionError, VarInt};

use super::{EventSender, NodeEvent};
use crate::error::Result;
use crate::storage::SharedStore;

/// Application close codes.
pub(super) const CLOSE_OK: VarInt = VarInt::from_u32(0);
const CLOSE_UNAUTHORIZED: VarInt = VarInt::from_u32(401);

#[derive(Debug, Clone)]
pub(super) struct PeerGuard {
    pub(super) store: SharedStore,
    pub(super) events: EventSender,
}

impl PeerGuard {
    /// Close the connection unless the remote device is paired right now.
    pub(super) async fn admit(&self, connection: &Connection) -> Result<bool> {
        let peer = connection.remote_id().to_string();
        let endpoint_id = peer.clone();
        let is_paired = self
            .store
            .with_async(move |store| {
                let devices = store.library().devices_by_endpoint(&endpoint_id)?;
                Ok(!devices.is_empty())
            })
            .await?;
        if !is_paired {
            log::warn!("rejected connection from unpaired device {peer}");
            connection.close(CLOSE_UNAUTHORIZED, b"not paired");
            let _ = self.events.send(NodeEvent::PeerRejected { peer }); // nobody listening is fine
        }
        Ok(is_paired)
    }
}

/// Whether the remote device refused us through its [`PeerGuard`].
pub(super) fn was_rejected(connection: &Connection) -> bool {
    matches!(
        connection.close_reason(),
        Some(ConnectionError::ApplicationClosed(close)) if close.error_code == CLOSE_UNAUTHORIZED
    )
}
