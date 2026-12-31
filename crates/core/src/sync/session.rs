//! Bidirectional reconciliation between two stores.
//!
//! The initiator drives: it walks the differing Merkle nodes, pulls the cells
//! it may be missing, pushes the ones the peer may be missing, and verifies
//! that both root hashes match. The acceptor only answers.

mod initiator;

use uuid::Uuid;

use super::{
    Hello, PROTOCOL_VERSION, SyncChannel, SyncError, SyncMessage, SyncProtocolError, SyncStats,
};
use crate::error::Result;
use crate::progress::Progress;
use crate::storage::{DsotStore, SharedStore};

const DEFAULT_BATCH_SIZE: u32 = 500;
const MAX_BATCH_SIZE: u32 = 5_000;

/// Runs one side of the sync protocol over any [`SyncChannel`].
#[derive(Debug, Clone)]
pub struct SyncSession {
    store: SharedStore,
    batch_size: u32,
    /// The library that both devices agreed on.
    library_id: Option<Uuid>,
    /// Who wants to know what is exchanged, and the name of the peer.
    watcher: Option<(String, Progress)>,
}

impl SyncSession {
    pub const fn new(store: SharedStore) -> Self {
        Self {
            store,
            batch_size: DEFAULT_BATCH_SIZE,
            library_id: None,
            watcher: None,
        }
    }

    /// Describe the progress of [`Self::initiate`].
    #[must_use]
    pub fn watched(mut self, peer: &str, progress: &Progress) -> Self {
        self.watcher = Some((peer.to_string(), progress.clone()));
        self
    }

    fn describe(&self, stats: &SyncStats) {
        if let Some((peer, progress)) = &self.watcher {
            let (sent, received) = (stats.cells_sent, stats.cells_received);
            progress.set_detail(format!("{peer} — {sent} changes sent, {received} received"));
        }
    }

    /// Maximum number of cells per message.
    #[must_use]
    pub fn with_batch_size(mut self, batch_size: u32) -> Self {
        self.batch_size = batch_size.clamp(1, MAX_BATCH_SIZE);
        self
    }

    /// Start a session and drive it to completion.
    pub async fn initiate<C: SyncChannel>(&self, channel: &mut C) -> Result<SyncStats> {
        let result = self.drive(channel).await;
        report_failure(channel, result).await
    }

    /// Serve a session started by the peer.
    pub async fn accept<C: SyncChannel>(&self, channel: &mut C) -> Result<SyncStats> {
        let result = self.serve(channel).await;
        report_failure(channel, result).await
    }

    /// Fail from now on if this device moves to another library, whose content
    /// must not get mixed with that of the peer.
    fn bound_to(&self, library_id: Uuid) -> Self {
        Self {
            library_id: Some(library_id),
            ..self.clone()
        }
    }

    async fn with_store<R: Send + 'static>(
        &self,
        action: impl FnOnce(&mut DsotStore) -> Result<R> + Send + 'static,
    ) -> Result<R> {
        let expected = self.library_id;
        self.store
            .with_async(move |store| {
                let local = store.library_id();
                match expected.filter(|expected| *expected != local) {
                    Some(remote) => {
                        Err(SyncProtocolError::LibraryMismatch { local, remote }.into())
                    }
                    None => action(store),
                }
            })
            .await
    }

    async fn hello(&self) -> Result<Hello> {
        self.with_store(|store| {
            Ok(Hello {
                library_id: store.library_id(),
                protocol_version: PROTOCOL_VERSION,
                schema_epoch: store.schema_epoch(),
                device_id: store.node_id(),
                root_hash: store.root_hash()?,
            })
        })
        .await
    }

    async fn serve<C: SyncChannel>(&self, channel: &mut C) -> Result<SyncStats> {
        let remote = receive_hello(channel).await?;
        let local = self.hello().await?;
        check_compatible(&local, &remote)?;
        let session = self.bound_to(local.library_id);
        channel.send(SyncMessage::Hello(local)).await?;

        let mut stats = SyncStats::default();
        loop {
            let reply = match receive(channel).await? {
                SyncMessage::Done => return Ok(stats),
                request => session.answer(request, &mut stats).await?,
            };
            channel.send(reply).await?;
        }
    }

    async fn answer(&self, request: SyncMessage, stats: &mut SyncStats) -> Result<SyncMessage> {
        let (reply, delta) = self
            .with_store(move |store| {
                let mut delta = SyncStats::default();
                let reply = match request {
                    SyncMessage::MerkleReq { prefixes } => {
                        let nodes = prefixes
                            .into_iter()
                            .map(|prefix| {
                                let children = store.merkle_children(&prefix)?;
                                Ok((prefix, children))
                            })
                            .collect::<Result<_>>()?;
                        SyncMessage::MerkleRes { nodes }
                    }
                    SyncMessage::CellsReq {
                        prefixes,
                        cursor,
                        limit,
                    } => {
                        let limit = limit.clamp(1, MAX_BATCH_SIZE) as usize;
                        let page = store.cells_page(&prefixes, cursor.as_deref(), limit)?;
                        delta.cells_sent = page.cells.len() as u64;
                        SyncMessage::CellsBatch {
                            cells: page.cells,
                            has_more: page.has_more,
                        }
                    }
                    SyncMessage::CellsBatch { cells, .. } => {
                        store.apply_remote(&cells)?;
                        delta.cells_received = cells.len() as u64;
                        SyncMessage::CellsBatch {
                            cells: Vec::new(),
                            has_more: false,
                        }
                    }
                    SyncMessage::Verify { .. } => {
                        delta.rounds = 1;
                        let root_hash = store.root_hash()?;
                        SyncMessage::Verify { root_hash }
                    }
                    other => return Err(unexpected(&other)),
                };
                Ok((reply, delta))
            })
            .await?;
        stats.cells_sent += delta.cells_sent;
        stats.cells_received += delta.cells_received;
        stats.rounds += delta.rounds;
        Ok(reply)
    }
}

fn unexpected(message: &SyncMessage) -> crate::DsotError {
    SyncError::UnexpectedMessage(message.name()).into()
}

/// Receive a message, turning a peer-reported error into a local one.
async fn receive<C: SyncChannel>(channel: &mut C) -> Result<SyncMessage> {
    match channel.recv().await? {
        SyncMessage::Error(error) => Err(error.flipped().into()),
        message => Ok(message),
    }
}

async fn receive_hello<C: SyncChannel>(channel: &mut C) -> Result<Hello> {
    match receive(channel).await? {
        SyncMessage::Hello(hello) => Ok(hello),
        other => Err(unexpected(&other)),
    }
}

fn check_compatible(local: &Hello, remote: &Hello) -> Result<()> {
    if local.protocol_version != remote.protocol_version {
        return Err(SyncProtocolError::IncompatibleProtocolVersion {
            local: local.protocol_version,
            remote: remote.protocol_version,
        }
        .into());
    }
    if local.schema_epoch != remote.schema_epoch {
        return Err(SyncProtocolError::IncompatibleSchemaEpoch {
            local: local.schema_epoch,
            remote: remote.schema_epoch,
        }
        .into());
    }
    if local.library_id != remote.library_id {
        return Err(SyncProtocolError::LibraryMismatch {
            local: local.library_id,
            remote: remote.library_id,
        }
        .into());
    }
    Ok(())
}

/// Tell the peer why the session failed. Best effort: the peer may already be
/// gone, and the original error matters more.
async fn report_failure<C: SyncChannel>(
    channel: &mut C,
    result: Result<SyncStats>,
) -> Result<SyncStats> {
    if let Err(error) = &result {
        let message = SyncMessage::Error(SyncProtocolError::from_local(error));
        if let Err(send_error) = channel.send(message).await {
            log::debug!("could not report sync failure to peer: {send_error}");
        }
    }
    result
}
