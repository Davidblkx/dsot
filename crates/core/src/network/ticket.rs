//! Pairing tickets: everything a device needs to find and join a library.

use std::fmt;
use std::net::SocketAddr;
use std::str::FromStr;

use data_encoding::BASE64URL_NOPAD;
use iroh::{EndpointAddr, EndpointId, RelayUrl};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{DsotError, Result};

const PREFIX: &str = "dsot1";

/// One-time invitation. Whoever holds it can join the library, so it must be
/// shared privately.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingTicket {
    pub library_id: Uuid,
    pub endpoint_id: EndpointId,
    pub relay_url: Option<RelayUrl>,
    pub direct_addrs: Vec<SocketAddr>,
    pub(super) secret: [u8; 32],
}

impl PairingTicket {
    pub(super) fn new(library_id: Uuid, addr: &EndpointAddr, secret: [u8; 32]) -> Self {
        Self {
            library_id,
            endpoint_id: addr.id,
            relay_url: addr.relay_urls().next().cloned(),
            direct_addrs: addr.ip_addrs().copied().collect(),
            secret,
        }
    }

    pub fn encode(&self) -> Result<String> {
        let json =
            serde_json::to_vec(self).map_err(|e| DsotError::InvalidPairingTicket(e.to_string()))?;
        Ok(format!("{PREFIX}{}", BASE64URL_NOPAD.encode(&json)))
    }

    /// Where to reach the inviting device.
    pub fn endpoint_addr(&self) -> EndpointAddr {
        let mut addr = EndpointAddr::new(self.endpoint_id);
        if let Some(relay) = &self.relay_url {
            addr = addr.with_relay_url(relay.clone());
        }
        self.direct_addrs
            .iter()
            .fold(addr, |addr, ip| addr.with_ip_addr(*ip))
    }
}

impl FromStr for PairingTicket {
    type Err = DsotError;

    fn from_str(text: &str) -> Result<Self> {
        let invalid = |reason: String| DsotError::InvalidPairingTicket(reason);
        let encoded = text
            .trim()
            .strip_prefix(PREFIX)
            .ok_or_else(|| invalid(format!("tickets start with \"{PREFIX}\"")))?;
        let json = BASE64URL_NOPAD
            .decode(encoded.as_bytes())
            .map_err(|e| invalid(e.to_string()))?;
        serde_json::from_slice(&json).map_err(|e| invalid(e.to_string()))
    }
}

impl fmt::Debug for PairingTicket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PairingTicket")
            .field("library_id", &self.library_id)
            .field("endpoint_id", &self.endpoint_id)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tickets_round_trip_and_hide_their_secret() {
        let id = iroh::SecretKey::generate().public();
        let addr = EndpointAddr::new(id).with_ip_addr("127.0.0.1:4000".parse().unwrap());
        let ticket = PairingTicket::new(Uuid::new_v4(), &addr, [7; 32]);
        let parsed: PairingTicket = ticket.encode().unwrap().parse().unwrap();
        assert_eq!(parsed, ticket);
        assert_eq!(parsed.endpoint_addr(), addr);
        assert!(!format!("{ticket:?}").contains("secret"));
    }

    #[test]
    fn malformed_tickets_are_rejected() {
        for bad in ["", "hello", "dsot1", "dsot1!!!!", "dsot1e30"] {
            assert!(matches!(
                bad.parse::<PairingTicket>(),
                Err(DsotError::InvalidPairingTicket(_))
            ));
        }
    }
}
