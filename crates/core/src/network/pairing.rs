//! One-time pairing handshake.

use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::Duration;

use iroh::endpoint::Connection;
use iroh::protocol::{AcceptError, ProtocolHandler};
use serde::{Deserialize, Serialize};
use tokio::time::timeout;
use uuid::Uuid;

use super::auth::CLOSE_OK;
use super::framing::{recv_frame, send_frame};
use super::{EventSender, NodeEvent, PairingTicket, network_error};
use crate::error::{DsotError, Result};
use crate::model::PairedDevice;
use crate::storage::SharedStore;

pub const PAIR_ALPN: &[u8] = b"/dsot/pair/1";

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(30);
/// Handshake messages come from strangers, so keep them small.
const MAX_HANDSHAKE_BYTES: usize = 4 * 1024;
const MAX_NAME_CHARS: usize = 100;

#[derive(Debug, Serialize, Deserialize)]
struct PairRequest {
    secret: [u8; 32],
    device_name: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct PairResponse {
    accepted: bool,
    /// Present only when accepted.
    library_id: Option<Uuid>,
    host_name: Option<String>,
}

/// The currently open invitation, if any.
#[derive(Debug, Clone, Default)]
pub(super) struct Invitation(Arc<Mutex<Option<[u8; 32]>>>);

impl Invitation {
    /// Open a new invitation, replacing any previous one.
    pub(super) fn open(&self) -> Result<[u8; 32]> {
        let mut secret = [0; 32];
        getrandom::fill(&mut secret).map_err(network_error)?;
        *self.lock() = Some(secret);
        Ok(secret)
    }

    pub(super) fn cancel(&self) {
        *self.lock() = None;
    }

    /// Consume the invitation if `candidate` matches it.
    fn redeem(&self, candidate: &[u8; 32]) -> bool {
        let mut current = self.lock();
        // Comparing BLAKE3 hashes takes constant time.
        let valid = current
            .as_ref()
            .is_some_and(|secret| blake3::hash(secret) == blake3::hash(candidate));
        if valid {
            *current = None;
        }
        valid
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<[u8; 32]>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Peers choose their own name; keep it printable and short.
fn clean_name(name: &str) -> String {
    let name: String = name
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect();
    if name.trim().is_empty() {
        return "unnamed device".to_string();
    }
    name.trim().to_string()
}

/// Shared, updatable device name announced in pairing handshakes.
#[derive(Debug, Clone)]
pub(super) struct DeviceName(Arc<RwLock<String>>);

impl DeviceName {
    pub(super) fn new(name: impl Into<String>) -> Self {
        Self(Arc::new(RwLock::new(name.into())))
    }

    pub(super) fn get(&self) -> String {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn set(&self, name: &str) {
        let mut current = self.0.write().unwrap_or_else(PoisonError::into_inner);
        name.clone_into(&mut current);
    }
}

/// Accepts a device presenting the secret of the open invitation.
#[derive(Debug, Clone)]
pub(super) struct PairProtocolHandler {
    pub(super) store: SharedStore,
    pub(super) invitation: Invitation,
    pub(super) device_name: DeviceName,
    pub(super) events: EventSender,
}

impl PairProtocolHandler {
    async fn serve(&self, connection: &Connection) -> Result<Option<PairedDevice>> {
        let (mut send, mut recv) = connection.accept_bi().await.map_err(network_error)?;
        let request: PairRequest = recv_frame(&mut recv, MAX_HANDSHAKE_BYTES).await?;

        let device = if self.invitation.redeem(&request.secret) {
            let endpoint_id = connection.remote_id().to_string();
            let name = clean_name(&request.device_name);
            Some(
                self.store
                    .with_async(move |store| store.library().register_device(&endpoint_id, &name))
                    .await?,
            )
        } else {
            None
        };
        if let Some(device) = device.clone() {
            // Announced before replying, so it always precedes the first sync.
            let _ = self.events.send(NodeEvent::Paired { device });
        }
        let accepted = device.is_some();
        let library_id = self
            .store
            .with_async(|store| Ok(store.library_id()))
            .await?;
        let response = PairResponse {
            accepted,
            library_id: accepted.then_some(library_id),
            host_name: accepted.then(|| self.device_name.get()),
        };
        send_frame(&mut send, &response).await?;
        send.finish().map_err(network_error)?;
        connection.closed().await; // the joiner closes after reading
        Ok(device)
    }
}

impl ProtocolHandler for PairProtocolHandler {
    async fn accept(&self, connection: Connection) -> std::result::Result<(), AcceptError> {
        let peer = connection.remote_id();
        match timeout(HANDSHAKE_TIMEOUT, self.serve(&connection)).await {
            Ok(Ok(Some(device))) => log::info!("paired with {} ({peer})", device.name),
            Ok(Ok(None)) => log::warn!("rejected pairing attempt from {peer}"),
            Ok(Err(error)) => log::warn!("pairing with {peer} failed: {error}"),
            Err(_) => log::warn!("pairing with {peer} timed out"),
        }
        connection.close(CLOSE_OK, b"done");
        Ok(())
    }
}

/// Run the joining side: prove knowledge of the secret, then bind the local
/// store to the library, replacing its own if allowed, and register the host.
pub(super) async fn join(
    store: &SharedStore,
    connection: &Connection,
    ticket: &PairingTicket,
    device_name: &str,
    replace: bool,
) -> Result<PairedDevice> {
    let exchange = async {
        let (mut send, mut recv) = connection.open_bi().await.map_err(network_error)?;
        let request = PairRequest {
            secret: ticket.secret,
            device_name: device_name.to_string(),
        };
        send_frame(&mut send, &request).await?;
        recv_frame::<PairResponse>(&mut recv, MAX_HANDSHAKE_BYTES).await
    };
    let response = timeout(HANDSHAKE_TIMEOUT, exchange)
        .await
        .map_err(|_| DsotError::Network("pairing timed out".to_string()));
    connection.close(CLOSE_OK, b"done");
    let response = response??;

    if !response.accepted {
        return Err(DsotError::PairingRejected(
            "the ticket is invalid or was already used".to_string(),
        ));
    }
    if response.library_id != Some(ticket.library_id) {
        return Err(DsotError::PairingRejected(
            "the inviting device now uses a different library".to_string(),
        ));
    }
    // Nothing on this device was changed until here.
    let name = clean_name(response.host_name.as_deref().unwrap_or_default());
    register_host(store, ticket, name, replace).await
}

async fn register_host(
    store: &SharedStore,
    ticket: &PairingTicket,
    name: String,
    replace: bool,
) -> Result<PairedDevice> {
    let library_id = ticket.library_id;
    let endpoint_id = ticket.endpoint_id.to_string();
    store
        .with_async(move |store| {
            if replace {
                store.replace_library(library_id)?;
            } else {
                store.join_library(library_id)?;
            }
            store.library().register_device(&endpoint_id, &name)
        })
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invitations_are_single_use() {
        let invitation = Invitation::default();
        assert!(!invitation.redeem(&[0; 32]));
        let secret = invitation.open().unwrap();
        assert!(!invitation.redeem(&[0; 32]), "wrong secret");
        assert!(invitation.redeem(&secret));
        assert!(!invitation.redeem(&secret), "already used");

        let secret = invitation.open().unwrap();
        invitation.cancel();
        assert!(!invitation.redeem(&secret), "cancelled");
    }

    #[test]
    fn peer_names_are_sanitized() {
        assert_eq!(clean_name(" nas\u{1b}[2J\n"), "nas[2J");
        assert_eq!(clean_name("\n"), "unnamed device");
        assert_eq!(clean_name(&"x".repeat(500)).len(), MAX_NAME_CHARS);
    }
}
