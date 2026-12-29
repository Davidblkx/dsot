//! Peer-first networking built on Iroh.
//!
//! Connects the owner's devices directly over QUIC with cryptographic peer
//! identity (`EndpointId`), and carries the transport-agnostic `sync` protocol.

mod framing;
mod identity;
mod pairing;
mod sync_transport;
mod ticket;

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use iroh::endpoint::{PortmapperConfig, presets};
use iroh::protocol::Router;
use iroh::{Endpoint, RelayMode, RelayUrl};
use tokio::sync::broadcast;
use tokio::time::timeout;

pub use framing::MAX_FRAME_BYTES;
pub use identity::{DeviceIdentity, open_device};
pub use iroh::{EndpointAddr, EndpointId};
pub use pairing::PAIR_ALPN;
pub use sync_transport::{IrohSyncChannel, SYNC_ALPN};
pub use ticket::PairingTicket;

use crate::config::NetworkConfig;
use crate::error::{DsotError, Result};
use crate::model::PairedDevice;
use crate::storage::SharedStore;
use crate::sync::SyncStats;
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
    invitation: Invitation,
    device_name: String,
    events: EventSender,
    relay_enabled: bool,
}

impl DsotNode {
    /// Bind the endpoint and start serving paired peers.
    pub async fn start(
        identity: &DeviceIdentity,
        store: SharedStore,
        config: &NetworkConfig,
        device_name: &str,
    ) -> Result<Self> {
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
        let router = Router::builder(endpoint)
            .accept(
                SYNC_ALPN,
                SyncProtocolHandler {
                    store: store.clone(),
                    events: events.clone(),
                },
            )
            .accept(
                PAIR_ALPN,
                PairProtocolHandler {
                    store: store.clone(),
                    invitation: invitation.clone(),
                    device_name: device_name.to_string(),
                    events: events.clone(),
                },
            )
            .spawn();
        Ok(Self {
            router,
            store,
            invitation,
            device_name: device_name.to_string(),
            events,
            relay_enabled: config.relay_enabled,
        })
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
    pub async fn pair(&self, ticket: &PairingTicket) -> Result<PairedDevice> {
        // Check first: a doomed attempt must not use up the invitation.
        let library_id = ticket.library_id;
        self.store
            .with_async(move |store| store.check_can_join(library_id))
            .await?;
        let connection = self.connect(ticket.endpoint_addr(), PAIR_ALPN).await?;
        pairing::join(&self.store, &connection, ticket, &self.device_name).await
    }

    /// Sync with a paired device. An `EndpointId` alone relies on address
    /// lookup; an `EndpointAddr` may carry known addresses.
    pub async fn sync_with(&self, peer: impl Into<EndpointAddr>) -> Result<SyncStats> {
        let connection = self.connect(peer.into(), SYNC_ALPN).await?;
        sync_transport::initiate(self.store.clone(), &connection).await
    }

    async fn connect(&self, addr: EndpointAddr, alpn: &[u8]) -> Result<iroh::endpoint::Connection> {
        let id = addr.id;
        timeout(CONNECT_TIMEOUT, self.router.endpoint().connect(addr, alpn))
            .await
            .map_err(|_| DsotError::Network(format!("timed out connecting to {id}")))?
            .map_err(network_error)
    }

    /// Stop serving and close all connections.
    pub async fn shutdown(self) -> Result<()> {
        self.router.shutdown().await.map_err(network_error)
    }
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
