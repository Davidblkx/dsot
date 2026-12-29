use std::fmt;
use std::str::FromStr;

use data_encoding::HEXLOWER;

use super::SyncError;

/// Compact, deterministic device identifier used to break clock ties.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId([u8; 8]);

impl NodeId {
    pub const fn new(bytes: [u8; 8]) -> Self {
        Self(bytes)
    }

    /// First 8 bytes of the BLAKE3 hash of `input`.
    pub fn from_bytes_hashed(input: &[u8]) -> Self {
        let [a, b, c, d, e, f, g, h, ..] = *blake3::hash(input).as_bytes();
        Self([a, b, c, d, e, f, g, h])
    }

    /// Derive from a device public key.
    pub fn from_public_key_bytes(key: &[u8]) -> Self {
        Self::from_bytes_hashed(key)
    }

    pub const fn as_bytes(&self) -> &[u8; 8] {
        &self.0
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&HEXLOWER.encode(&self.0))
    }
}

impl fmt::Debug for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "NodeId({self})")
    }
}

impl FromStr for NodeId {
    type Err = SyncError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        HEXLOWER
            .decode(s.as_bytes())
            .ok()
            .and_then(|bytes| bytes.try_into().ok())
            .map(Self)
            .ok_or_else(|| SyncError::InvalidNodeId(s.to_string()))
    }
}

super::serde_as_string!(NodeId);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_rejects_malformed_input() {
        let id = NodeId::from_public_key_bytes(b"key");
        assert_eq!(id, NodeId::from_bytes_hashed(b"key"));
        assert_eq!(id.to_string().len(), 16);
        assert_eq!(id.to_string().parse::<NodeId>().unwrap(), id);
        for bad in [
            "",
            "0123",
            "0123456789abcdeg",
            "0123456789abcdef00",
            "0123456789ABCDEF",
        ] {
            assert!(bad.parse::<NodeId>().is_err(), "{bad}");
        }
    }
}
