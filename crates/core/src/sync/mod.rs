//! Transport-agnostic metadata synchronization engine.
//!
//! State is replicated as last-writer-wins cells ordered by hybrid logical
//! clocks (see ADR 001). Nothing in this module depends on a transport.

/// Serialize a `Display + FromStr` type as its string form.
macro_rules! serde_as_string {
    ($name:ident) => {
        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                <String as serde::Deserialize>::deserialize(d)?
                    .parse()
                    .map_err(serde::de::Error::custom)
            }
        }
    };
}
use serde_as_string;

mod cell;
mod error;
mod hlc;
mod node_id;
mod protocol;
mod session;

pub use cell::{CellValue, DELETED_COLUMN, SyncCell};
pub use error::SyncError;
pub(crate) use hlc::civil_from_days;
pub use hlc::{DEFAULT_MAX_DRIFT_MS, Hlc, HlcClock, SystemTimeSource, TimeSource};
pub use node_id::NodeId;
pub use protocol::{
    Hello, MerkleNode, PROTOCOL_VERSION, SCHEMA_EPOCH, SyncChannel, SyncMessage, SyncProtocolError,
    SyncStats,
};
pub use session::SyncSession;
