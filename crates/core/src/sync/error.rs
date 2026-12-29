use thiserror::Error;

/// Failures of the sync primitives and of a sync session.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SyncError {
    #[error("invalid node id: {0}")]
    InvalidNodeId(String),

    #[error("invalid hybrid logical clock: {0}")]
    InvalidHlc(String),

    #[error("invalid cell value: {0}")]
    InvalidCellValue(String),

    #[error(
        "remote clock is {ahead_ms} ms ahead of this device (limit {max_drift_ms} ms); \
         check the date and time on both devices"
    )]
    ClockDriftExceeded { ahead_ms: u64, max_drift_ms: u64 },

    #[error("too many changes within one clock tick")]
    ClockCounterOverflow,

    #[error("invalid merkle prefix: {0}")]
    InvalidPrefix(String),

    #[error("invalid cells cursor")]
    InvalidCursor,

    #[error("unexpected sync message: {0}")]
    UnexpectedMessage(&'static str),

    #[error("sync channel closed before the session finished")]
    ChannelClosed,

    #[error("devices did not converge after {rounds} rounds; try syncing again")]
    NotConverged { rounds: u32 },
}
