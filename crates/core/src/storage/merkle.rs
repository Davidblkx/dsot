//! Incremental Merkle trie over clock time.
//!
//! Nodes are UTC time buckets (root, year, month, day, hour, minute). A node's
//! hash is the XOR of the hashes of all cells below it, so updates are
//! order-independent and cost one write per level.

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension};

use super::cells;
use crate::error::Result;
use crate::sync::{Hlc, SyncError};

pub type Hash = [u8; 32];

/// Digits of `YYYYMMDDHHMM` used at each trie level.
const LEVELS: [usize; 6] = [0, 4, 6, 8, 10, 12];
const LEAF_LEN: usize = 12;
const EMPTY: Hash = [0; 32];

/// Whether `prefix` is a leaf (minute) bucket.
pub fn is_leaf(prefix: &str) -> bool {
    prefix.len() == LEAF_LEN
}

fn validate(prefix: &str) -> Result<()> {
    if LEVELS.contains(&prefix.len()) && prefix.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(());
    }
    Err(SyncError::InvalidPrefix(prefix.to_string()).into())
}

/// Pending XOR changes, combined in memory before being written.
#[derive(Debug, Default)]
pub(super) struct MerkleDelta {
    nodes: BTreeMap<String, Hash>,
}

impl MerkleDelta {
    /// Add a cell hash, or remove it if it is already included.
    pub(super) fn toggle(&mut self, hlc: &Hlc, hash: &Hash) {
        let text = hlc.to_string();
        let bucket: String = text[..16].chars().filter(char::is_ascii_digit).collect();
        for len in LEVELS {
            let node = self.nodes.entry(bucket[..len].to_string()).or_insert(EMPTY);
            xor_into(node, hash);
        }
    }

    pub(super) fn flush(self, tx: &Connection) -> Result<()> {
        for (prefix, delta) in self.nodes {
            let mut hash = node_hash(tx, &prefix)?.unwrap_or(EMPTY);
            xor_into(&mut hash, &delta);
            if hash == EMPTY {
                tx.prepare_cached("DELETE FROM sync_merkle WHERE prefix = ?1")?
                    .execute([&prefix])?;
            } else {
                tx.prepare_cached(
                    "INSERT INTO sync_merkle (prefix, hash) VALUES (?1, ?2)
                     ON CONFLICT (prefix) DO UPDATE SET hash = excluded.hash",
                )?
                .execute((&prefix, &hash))?;
            }
        }
        Ok(())
    }
}

fn xor_into(target: &mut Hash, other: &Hash) {
    for (a, b) in target.iter_mut().zip(other) {
        *a ^= b;
    }
}

fn node_hash(conn: &Connection, prefix: &str) -> Result<Option<Hash>> {
    Ok(conn
        .prepare_cached("SELECT hash FROM sync_merkle WHERE prefix = ?1")?
        .query_row([prefix], |row| row.get(0))
        .optional()?)
}

/// Hash of the whole library; all zeros when empty.
pub(super) fn root_hash(conn: &Connection) -> Result<Hash> {
    Ok(node_hash(conn, "")?.unwrap_or(EMPTY))
}

/// Non-empty child buckets of `prefix`, in time order.
pub(super) fn children(conn: &Connection, prefix: &str) -> Result<Vec<(String, Hash)>> {
    validate(prefix)?;
    let Some(child_len) = LEVELS.into_iter().find(|len| *len > prefix.len()) else {
        return Ok(Vec::new());
    };
    let mut statement = conn.prepare_cached(
        "SELECT prefix, hash FROM sync_merkle
         WHERE prefix > ?1 AND prefix < ?1 || ':' AND length(prefix) = ?2
         ORDER BY prefix",
    )?;
    let rows = statement.query_map((prefix, child_len as i64), |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Half-open range of clock strings covered by `prefix`.
pub(super) fn hlc_range(prefix: &str) -> Result<(String, String)> {
    validate(prefix)?;
    let mut start = String::with_capacity(16);
    for (index, digit) in prefix.chars().enumerate() {
        match index {
            4 | 6 => start.push('-'),
            8 => start.push('T'),
            10 => start.push(':'),
            _ => {}
        }
        start.push(digit);
    }
    let end = format!("{start}~"); // '~' sorts after every clock character
    Ok((start, end))
}

/// Recompute the whole trie from `sync_cells`.
pub(super) fn rebuild(tx: &Connection) -> Result<()> {
    tx.execute("DELETE FROM sync_merkle", [])?;
    let mut delta = MerkleDelta::default();
    cells::for_each(tx, |cell| {
        delta.toggle(&cell.hlc, &cell.cell_hash()?);
        Ok(())
    })?;
    delta.flush(tx)
}
