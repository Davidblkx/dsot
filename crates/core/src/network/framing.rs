//! Length-prefixed JSON frames.

use iroh::endpoint::{RecvStream, SendStream};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::network_error;
use crate::error::{DsotError, Result};

pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;

fn check_size(size: usize, limit: usize) -> Result<()> {
    if size > limit {
        return Err(DsotError::FrameTooLarge { size, limit });
    }
    Ok(())
}

pub(super) async fn send_frame<T: Serialize>(stream: &mut SendStream, message: &T) -> Result<()> {
    let payload = serde_json::to_vec(message).map_err(network_error)?;
    check_size(payload.len(), MAX_FRAME_BYTES)?;
    let length = u32::try_from(payload.len()).map_err(network_error)?;
    stream
        .write_all(&length.to_be_bytes())
        .await
        .map_err(network_error)?;
    stream.write_all(&payload).await.map_err(network_error)
}

/// Receive a frame of at most `limit` bytes.
pub(super) async fn recv_frame<T: DeserializeOwned>(
    stream: &mut RecvStream,
    limit: usize,
) -> Result<T> {
    let mut header = [0; 4];
    stream
        .read_exact(&mut header)
        .await
        .map_err(network_error)?;
    let size = u32::from_be_bytes(header) as usize;
    check_size(size, limit)?;
    let mut payload = vec![0; size];
    stream
        .read_exact(&mut payload)
        .await
        .map_err(network_error)?;
    serde_json::from_slice(&payload).map_err(network_error)
}
