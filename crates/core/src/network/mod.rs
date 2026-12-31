//! Peer-first networking built on Iroh.
//!
//! Connects the owner's devices directly over QUIC with cryptographic peer
//! identity (`EndpointId`), and carries the transport-agnostic `sync` protocol.

mod auth;
mod blob_store;
mod blobs;
mod framing;
mod identity;
mod lazy;
mod mesh;
mod pairing;
mod sync_transport;
mod ticket;

use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;

use iroh::endpoint::{Connection, PortmapperConfig, presets};
use iroh::protocol::Router;
use iroh::{Endpoint, RelayMode, RelayUrl};
use tokio::sync::broadcast;
use tokio::time::timeout;

pub use blobs::{BLOBS_ALPN, IrohPeerBackend};
pub use framing::MAX_FRAME_BYTES;
pub use identity::{DeviceIdentity, open_device};
pub use iroh::{EndpointAddr, EndpointId};
pub use lazy::LazyNode;
pub use mesh::{NetworkSyncReport, SyncOutcome};
pub use pairing::PAIR_ALPN;
pub use sync_transport::{IrohSyncChannel, SYNC_ALPN};
pub use ticket::PairingTicket;

use crate::config::{DsotConfig, NetworkConfig};
use crate::error::{DsotError, Result};
use crate::files::{FileBackend, LocalStorage};
use crate::model::{AudioAsset, PairedDevice};
use crate::storage::SharedStore;
use crate::sync::{SyncSession, SyncStats};
use auth::PeerGuard;
use blobs::BlobProtocolHandler;
use pairing::DeviceName;
use pairing::{Invitation, PairProtocolHandler};
use sync_transport::SyncProtocolHandler;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// How long an invitation waits for a relay before listing only direct
/// addresses.
const ONLINE_TIMEOUT: Duration = Duration::from_secs(10);

/// Something that happened while serving peers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeEvent {
    Paired { device: PairedDevice },
    SyncCompleted { peer: String, stats: SyncStats },
    SyncFailed { peer: String, error: String },
    PeerRejected { peer: String },
}

type EventSender = broadcast::Sender<NodeEvent>;

fn network_error(error: impl std::fmt::Display) -> DsotError {
    DsotError::Network(format!("{error:#}"))
}

/// Relay selection for the given configuration (see ADR 003).
pub fn relay_mode(config: &NetworkConfig) -> Result<RelayMode> {
    if !config.relay_enabled {
        return Ok(RelayMode::Disabled);
    }
    if config.relay_urls.is_empty() {
        return Ok(RelayMode::Default);
    }
    let urls = config
        .relay_urls
        .iter()
        .map(|url| url.parse::<RelayUrl>().map_err(network_error))
        .collect::<Result<Vec<_>>>()?;
    Ok(RelayMode::custom(urls))
}

/// This device on the network: accepts paired peers and connects to them.
#[derive(Debug)]
pub struct DsotNode {
    router: Router,
    store: SharedStore,
    storage: LocalStorage,
    invitation: Invitation,
    device_name: DeviceName,
    events: EventSender,
    relay_enabled: bool,
    peer_priority: u16,
}

impl DsotNode {
    /// Bind the endpoint and start serving paired peers.
    pub async fn start(
        identity: &DeviceIdentity,
        store: SharedStore,
        config: &DsotConfig,
    ) -> Result<Self> {
        let storage = LocalStorage::new(store.clone(), identity.endpoint_id(), config);
        let (own, name) = (
            identity.endpoint_id().to_string(),
            config.device.name.clone(),
        );
        store
            .with_async(move |s| s.library().sync_own_device_name(&own, &name))
            .await?;
        let device_name = DeviceName::new(&config.device.name);
        let config = &config.network;
        let mode = relay_mode(config)?;
        // Without relays, also skip public address lookup and router probing,
        // so nothing leaves the local network.
        let builder = if config.relay_enabled {
            Endpoint::builder(presets::N0)
        } else {
            Endpoint::builder(presets::Minimal).portmapper_config(PortmapperConfig::Disabled)
        };
        let endpoint = builder
            .relay_mode(mode)
            .secret_key(identity.secret_key())
            .bind()
            .await
            .map_err(network_error)?;

        let (events, _) = broadcast::channel(64);
        let invitation = Invitation::default();
        let guard = PeerGuard {
            store: store.clone(),
            events: events.clone(),
        };
        let router = Router::builder(endpoint)
            .accept(
                SYNC_ALPN,
                SyncProtocolHandler {
                    guard: guard.clone(),
                },
            )
            .accept(BLOBS_ALPN, BlobProtocolHandler::new(guard, storage.clone()))
            .accept(
                PAIR_ALPN,
                PairProtocolHandler {
                    store: store.clone(),
                    invitation: invitation.clone(),
                    device_name: device_name.clone(),
                    events: events.clone(),
                },
            )
            .spawn();
        Ok(Self {
            router,
            store,
            storage,
            invitation,
            device_name,
            events,
            relay_enabled: config.relay_enabled,
            peer_priority: config.peer_priority,
        })
    }

    /// Update the name announced in future pairing handshakes.
    pub fn set_device_name(&self, name: &str) {
        self.device_name.set(name);
    }

    pub fn endpoint_id(&self) -> EndpointId {
        self.router.endpoint().id()
    }

    /// Events from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<NodeEvent> {
        self.events.subscribe()
    }

    /// Addresses at which this node can currently be reached.
    pub fn addr(&self) -> EndpointAddr {
        let endpoint = self.router.endpoint();
        let mut addr = endpoint.addr();
        if !self.relay_enabled {
            // Peers on the same machine can always use loopback.
            for socket in endpoint.bound_sockets().iter().filter(|s| s.is_ipv4()) {
                let loopback = SocketAddr::from((Ipv4Addr::LOCALHOST, socket.port()));
                addr = addr.with_ip_addr(loopback);
            }
        }
        addr
    }

    /// Open an invitation for one device, replacing any previous one.
    pub async fn invite(&self) -> Result<PairingTicket> {
        let online = self.router.endpoint().online();
        if self.relay_enabled && timeout(ONLINE_TIMEOUT, online).await.is_err() {
            log::warn!("no relay reachable; the ticket only works on the local network");
        }
        let library_id = self
            .store
            .with_async(|store| Ok(store.library_id()))
            .await?;
        let secret = self.invitation.open()?;
        Ok(PairingTicket::new(library_id, &self.addr(), secret))
    }

    pub fn cancel_invitation(&self) {
        self.invitation.cancel();
    }

    /// Join the library of the device that issued `ticket`.
    ///
    /// If this device already has another library, `replace` allows to drop it,
    /// which happens once the other device accepted the ticket.
    pub async fn pair(&self, ticket: &PairingTicket, replace: bool) -> Result<PairedDevice> {
        let library_id = ticket.library_id;
        if !replace {
            // Checked first: a doomed attempt must not use up the invitation.
            self.store
                .with_async(move |store| store.check_can_join(library_id))
                .await?;
        }
        let connection = self.connect(ticket.endpoint_addr(), PAIR_ALPN).await?;
        let device = pairing::join(
            &self.store,
            &connection,
            ticket,
            &self.device_name.get(),
            replace,
        )
        .await?;
        // An open invitation may be for the library that was left.
        self.cancel_invitation();
        Ok(device)
    }

    /// Sync with a paired device. An `EndpointId` alone relies on address
    /// lookup; an `EndpointAddr` may carry known addresses.
    pub async fn sync_with(&self, peer: impl Into<EndpointAddr>) -> Result<SyncStats> {
        self.run_session(peer.into(), SyncSession::new(self.store.clone()))
            .await
    }

    async fn run_session(&self, peer: EndpointAddr, session: SyncSession) -> Result<SyncStats> {
        let connection = self.connect(peer, SYNC_ALPN).await?;
        sync_transport::initiate(session, &connection).await
    }

    /// Read-only access to the files of a paired device.
    pub fn peer_backend(&self, peer: impl Into<EndpointAddr>) -> IrohPeerBackend {
        let endpoint = self.router.endpoint().clone();
        IrohPeerBackend::new(endpoint, peer.into(), self.peer_priority)
    }

    /// Download an asset from a paired device into the cache.
    pub async fn fetch_blob(
        &self,
        peer: impl Into<EndpointAddr>,
        asset: &AudioAsset,
    ) -> Result<PathBuf> {
        let backend = self.peer_backend(peer);
        let cache = self.storage.cache();
        backend
            .download_to_cache(asset, &asset.blake3, &cache)
            .await
    }

    async fn connect(&self, addr: EndpointAddr, alpn: &[u8]) -> Result<Connection> {
        connect(self.router.endpoint(), addr, alpn, CONNECT_TIMEOUT).await
    }

    /// Stop serving and close all connections.
    pub async fn shutdown(&self) -> Result<()> {
        self.router.shutdown().await.map_err(network_error)
    }
}

impl PairedDevice {
    /// How to reach it, as far as the registry knows.
    pub fn endpoint_addr(&self) -> Result<EndpointAddr> {
        let id = self.endpoint_id.parse::<EndpointId>();
        let id = id.map_err(|_| DsotError::InvalidId(self.endpoint_id.clone()))?;
        Ok(EndpointAddr::new(id))
    }
}

async fn connect(
    endpoint: &Endpoint,
    addr: EndpointAddr,
    alpn: &[u8],
    limit: Duration,
) -> Result<Connection> {
    let id = addr.id;
    timeout(limit, endpoint.connect(addr, alpn))
        .await
        .map_err(|_| DsotError::Network(format!("timed out connecting to {id}")))?
        .map_err(network_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_mode_follows_configuration() {
        let mut config = NetworkConfig::default();
        assert_eq!(relay_mode(&config).unwrap(), RelayMode::Default);
        config.relay_urls = vec!["https://relay.example".into()];
        let RelayMode::Custom(map) = relay_mode(&config).unwrap() else {
            panic!("expected custom relays");
        };
        assert_eq!(map.len(), 1);
        config.relay_enabled = false;
        assert_eq!(relay_mode(&config).unwrap(), RelayMode::Disabled);
    }
}
