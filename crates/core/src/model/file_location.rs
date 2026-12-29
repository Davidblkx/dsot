use serde::{Deserialize, Serialize};

use super::EntityId;

lossless_enum! {
    /// Kind of storage holding a copy.
    BackendKind {
        Peer = "peer",
        S3 = "s3",
        GoogleDrive = "google_drive",
    }
}

/// A place any device can fetch an asset from. Synced, so it never contains
/// local paths or credentials.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileLocation {
    pub id: EntityId,
    pub asset_id: EntityId,
    pub backend_kind: BackendKind,
    /// `EndpointId` of a peer, or the configured name of a cloud backend.
    pub backend_ref: String,
    /// BLAKE3 hash for peers, object key for S3.
    pub locator: String,
    #[serde(default)]
    pub deleted: bool,
}

impl FileLocation {
    pub fn new(
        asset_id: EntityId,
        backend_kind: BackendKind,
        backend_ref: impl Into<String>,
        locator: impl Into<String>,
    ) -> Self {
        Self {
            id: EntityId::new(),
            asset_id,
            backend_kind,
            backend_ref: backend_ref.into(),
            locator: locator.into(),
            deleted: false,
        }
    }
}
