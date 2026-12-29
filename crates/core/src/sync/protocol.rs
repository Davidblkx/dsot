//! Wire messages of sync protocol V1.
//!
//! Messages use named fields, so fields added by newer versions are ignored by
//! older ones.

use std::future::Future;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use super::{NodeId, SyncCell, SyncError};
use crate::error::{DsotError, Result};

/// Version of the messages and diff algorithm.
pub const PROTOCOL_VERSION: u16 = 1;
/// Version of the data semantics; bumped only by breaking schema changes.
pub const SCHEMA_EPOCH: u16 = 1;

/// Identifies a device and its library state when a session starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    pub library_id: Uuid,
    pub protocol_version: u16,
    pub schema_epoch: u16,
    pub device_id: NodeId,
    pub root_hash: [u8; 32],
}

/// A Merkle prefix with the prefix and hash of each of its children.
pub type MerkleNode = (String, Vec<(String, [u8; 32])>);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SyncMessage {
    Hello(Hello),
    MerkleReq {
        prefixes: Vec<String>,
    },
    /// Child buckets of each requested prefix.
    MerkleRes {
        nodes: Vec<MerkleNode>,
    },
    CellsReq {
        prefixes: Vec<String>,
        cursor: Option<String>,
        limit: u32,
    },
    /// Answers `CellsReq`, or pushes cells. A push is acknowledged with an
    /// empty batch.
    CellsBatch {
        cells: Vec<SyncCell>,
        has_more: bool,
    },
    Verify {
        root_hash: [u8; 32],
    },
    Done,
    Error(SyncProtocolError),
}

impl SyncMessage {
    pub(super) const fn name(&self) -> &'static str {
        match self {
            Self::Hello(_) => "Hello",
            Self::MerkleReq { .. } => "MerkleReq",
            Self::MerkleRes { .. } => "MerkleRes",
            Self::CellsReq { .. } => "CellsReq",
            Self::CellsBatch { .. } => "CellsBatch",
            Self::Verify { .. } => "Verify",
            Self::Done => "Done",
            Self::Error(_) => "Error",
        }
    }
}

/// Reasons for refusing or aborting a session, sent to the other device.
/// `local` always refers to the device holding the value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Error)]
pub enum SyncProtocolError {
    #[error("devices belong to different libraries (local {local}, remote {remote})")]
    LibraryMismatch { local: Uuid, remote: Uuid },

    #[error("incompatible sync protocol versions (local {local}, remote {remote})")]
    IncompatibleProtocolVersion { local: u16, remote: u16 },

    #[error(
        "incompatible schema epochs (local {local}, remote {remote}); upgrade DSOT on {}",
        if local < remote { "this device" } else { "the other device" }
    )]
    IncompatibleSchemaEpoch { local: u16, remote: u16 },

    #[error("clocks differ too much; check the date and time on both devices")]
    ClockDriftExceeded,

    #[error("the other device failed: {0}")]
    Internal(String),
}

impl SyncProtocolError {
    /// The same error from the other device's point of view.
    #[must_use]
    pub(super) fn flipped(self) -> Self {
        match self {
            Self::LibraryMismatch { local, remote } => Self::LibraryMismatch {
                local: remote,
                remote: local,
            },
            Self::IncompatibleProtocolVersion { local, remote } => {
                Self::IncompatibleProtocolVersion {
                    local: remote,
                    remote: local,
                }
            }
            Self::IncompatibleSchemaEpoch { local, remote } => Self::IncompatibleSchemaEpoch {
                local: remote,
                remote: local,
            },
            other => other,
        }
    }

    pub(super) fn from_local(error: &DsotError) -> Self {
        match error {
            DsotError::SyncProtocol(error) => error.clone(),
            DsotError::Sync(SyncError::ClockDriftExceeded { .. }) => Self::ClockDriftExceeded,
            other => Self::Internal(other.to_string()),
        }
    }
}

/// Outcome of a successful session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncStats {
    pub cells_sent: u64,
    pub cells_received: u64,
    /// Reconciliation passes; 0 when both devices were already identical.
    pub rounds: u32,
}

/// Ordered, reliable message exchange with one peer.
pub trait SyncChannel: Send {
    fn send(&mut self, message: SyncMessage) -> impl Future<Output = Result<()>> + Send;
    fn recv(&mut self) -> impl Future<Output = Result<SyncMessage>> + Send;
}
