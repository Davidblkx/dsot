//! The driving side of a session: diff, pull, push, verify.

use std::collections::{BTreeMap, HashSet};

use super::{SyncSession, check_compatible, receive, receive_hello, unexpected};
use crate::error::Result;
use crate::storage::{Hash, cursor_after, is_leaf};
use crate::sync::{SyncCell, SyncChannel, SyncError, SyncMessage, SyncStats};

/// Prefixes per request, bounding the size of messages.
const PREFIX_CHUNK: usize = 128;
/// Passes before giving up when data keeps changing during the session.
const MAX_ROUNDS: u32 = 3;

/// Disjoint Merkle prefixes whose cells must be exchanged.
#[derive(Debug, Default)]
struct Diff {
    pull: Vec<String>,
    push: Vec<String>,
}

impl SyncSession {
    async fn root_hash(&self) -> Result<Hash> {
        self.with_store(|store| store.root_hash()).await
    }

    pub(super) async fn drive<C: SyncChannel>(&self, channel: &mut C) -> Result<SyncStats> {
        let local = self.hello().await?;
        channel.send(SyncMessage::Hello(local.clone())).await?;
        let remote = receive_hello(channel).await?;
        check_compatible(&local, &remote)?;
        let session = self.bound_to(local.library_id);

        let mut stats = SyncStats::default();
        let mut converged = local.root_hash == remote.root_hash;
        while !converged {
            if stats.rounds == MAX_ROUNDS {
                return Err(SyncError::NotConverged { rounds: MAX_ROUNDS }.into());
            }
            stats.rounds += 1;
            let diff = session.find_differences(channel).await?;
            let received = session.pull(channel, &diff.pull, &mut stats).await?;
            session
                .push(channel, &diff.push, &received, &mut stats)
                .await?;
            converged = session.verify(channel).await?;
        }
        channel.send(SyncMessage::Done).await?;
        Ok(stats)
    }

    /// Descend only into buckets whose hashes differ. A bucket missing on one
    /// side is transferred whole.
    async fn find_differences<C: SyncChannel>(&self, channel: &mut C) -> Result<Diff> {
        let mut diff = Diff::default();
        let mut frontier = vec![String::new()];
        while !frontier.is_empty() {
            let mut next = Vec::new();
            for chunk in frontier.chunks(PREFIX_CHUNK) {
                let prefixes = chunk.to_vec();
                channel.send(SyncMessage::MerkleReq { prefixes }).await?;
                let nodes = match receive(channel).await? {
                    SyncMessage::MerkleRes { nodes } => nodes,
                    other => return Err(unexpected(&other)),
                };
                let mut remote: BTreeMap<_, _> = nodes.into_iter().collect();
                let owned_chunk = chunk.to_vec();
                let local_nodes = self
                    .with_store(move |store| {
                        owned_chunk
                            .into_iter()
                            .map(|prefix| {
                                let children = store.merkle_children(&prefix)?;
                                Ok((prefix, children))
                            })
                            .collect::<Result<Vec<_>>>()
                    })
                    .await?;
                for (prefix, ours) in local_nodes {
                    let theirs = remote.remove(&prefix).unwrap_or_default();
                    compare_children(ours, theirs, &mut diff, &mut next);
                }
            }
            frontier = next;
        }
        Ok(diff)
    }

    /// Fetch and apply remote cells, returning the hashes of those received.
    async fn pull<C: SyncChannel>(
        &self,
        channel: &mut C,
        prefixes: &[String],
        stats: &mut SyncStats,
    ) -> Result<HashSet<Hash>> {
        let mut received = HashSet::new();
        for chunk in prefixes.chunks(PREFIX_CHUNK) {
            let mut cursor = None;
            loop {
                let request = SyncMessage::CellsReq {
                    prefixes: chunk.to_vec(),
                    cursor: cursor.take(),
                    limit: self.batch_size,
                };
                channel.send(request).await?;
                let (cells, has_more) = match receive(channel).await? {
                    SyncMessage::CellsBatch { cells, has_more } => (cells, has_more),
                    other => return Err(unexpected(&other)),
                };
                stats.cells_received += cells.len() as u64;
                self.describe(stats);
                for cell in &cells {
                    received.insert(cell.cell_hash()?);
                }
                let next_cursor = match cells.last() {
                    Some(last) if has_more => Some(cursor_after(last)?),
                    _ => None,
                };
                self.with_store(move |store| store.apply_remote(&cells))
                    .await?;
                match next_cursor {
                    Some(next) => cursor = Some(next),
                    None => break,
                }
            }
        }
        Ok(received)
    }

    /// Send local cells, skipping those the peer just sent us.
    async fn push<C: SyncChannel>(
        &self,
        channel: &mut C,
        prefixes: &[String],
        known: &HashSet<Hash>,
        stats: &mut SyncStats,
    ) -> Result<()> {
        for chunk in prefixes.chunks(PREFIX_CHUNK) {
            let mut cursor: Option<String> = None;
            loop {
                let owned_chunk = chunk.to_vec();
                let owned_cursor = cursor.clone();
                let limit = self.batch_size as usize;
                let page = self
                    .with_store(move |store| {
                        store.cells_page(&owned_chunk, owned_cursor.as_deref(), limit)
                    })
                    .await?;
                let next = page.cells.last().map(cursor_after).transpose()?;
                let cells = without_known(page.cells, known)?;
                if !cells.is_empty() {
                    stats.cells_sent += cells.len() as u64;
                    self.describe(stats);
                    let has_more = page.has_more;
                    channel
                        .send(SyncMessage::CellsBatch { cells, has_more })
                        .await?;
                    match receive(channel).await? {
                        SyncMessage::CellsBatch { .. } => {}
                        other => return Err(unexpected(&other)),
                    }
                }
                if !page.has_more {
                    break;
                }
                cursor = next;
            }
        }
        Ok(())
    }

    async fn verify<C: SyncChannel>(&self, channel: &mut C) -> Result<bool> {
        let root_hash = self.root_hash().await?;
        channel.send(SyncMessage::Verify { root_hash }).await?;
        match receive(channel).await? {
            SyncMessage::Verify { root_hash: remote } => Ok(remote == root_hash),
            other => Err(unexpected(&other)),
        }
    }
}

fn compare_children(
    ours: Vec<(String, Hash)>,
    theirs: Vec<(String, Hash)>,
    diff: &mut Diff,
    next: &mut Vec<String>,
) {
    let mut theirs: BTreeMap<_, _> = theirs.into_iter().collect();
    for (prefix, hash) in ours {
        match theirs.remove(&prefix) {
            None => diff.push.push(prefix),
            Some(other) if other == hash => {}
            Some(_) if is_leaf(&prefix) => {
                diff.pull.push(prefix.clone());
                diff.push.push(prefix);
            }
            Some(_) => next.push(prefix),
        }
    }
    diff.pull.extend(theirs.into_keys());
}

fn without_known(cells: Vec<SyncCell>, known: &HashSet<Hash>) -> Result<Vec<SyncCell>> {
    let mut unknown = Vec::with_capacity(cells.len());
    for cell in cells {
        if !known.contains(&cell.cell_hash()?) {
            unknown.push(cell);
        }
    }
    Ok(unknown)
}
