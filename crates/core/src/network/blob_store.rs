//! Serves local files in place through `iroh-blobs`.
//!
//! The stores that come with `iroh-blobs` keep their own copy of all content
//! (and a second database). This one instead looks every request up in
//! `local_files` and reads the file where it is.

use std::fs::File;
use std::io::{self, BufReader, ErrorKind};
use std::path::Path;

use bao_tree::io::EncodeError;
use bao_tree::io::mixed::{EncodedItem, traverse_ranges_validated};
use bao_tree::io::outboard::PreOrderOutboard;
use bao_tree::io::sync::CreateOutboard;
use iroh_blobs::Hash;
use iroh_blobs::api::Store;
use iroh_blobs::api::proto::{Command, ExportBaoMsg};
use iroh_blobs::protocol::ChunkRanges;
use iroh_blobs::store::IROH_BLOCK_SIZE;
use tokio::runtime::Handle;
use tokio::sync::mpsc;

use crate::files::{LocalCopy, LocalStorage};

type Outboard = PreOrderOutboard<Vec<u8>>;

/// A store that answers read requests only.
pub(super) fn spawn(storage: LocalStorage) -> Store {
    let (sender, mut commands) = mpsc::channel(32);
    tokio::spawn(async move {
        // Ends when the last `Store` is dropped.
        while let Some(command) = commands.recv().await {
            // Dropping any other command reports an error to its sender.
            if let Command::ExportBao(request) = command {
                tokio::spawn(export(storage.clone(), request));
            }
        }
    });
    Store::from_client(sender)
}

async fn export(storage: LocalStorage, request: ExportBaoMsg) {
    let ExportBaoMsg { inner, tx, .. } = request;
    let hash = inner.hash;
    let copies = storage.copies(&hash.to_hex().to_string()).await;
    let copies = copies.unwrap_or_else(|error| {
        log::error!("cannot look up {hash}: {error}");
        Vec::new()
    });
    let (sender, mut items) = mpsc::channel(8);
    // Reading and hashing block, so they get a thread of their own.
    let runtime = Handle::current();
    tokio::task::spawn_blocking(move || {
        runtime.block_on(encode(&copies, hash, inner.ranges, sender));
    });
    while let Some(item) = items.recv().await {
        if tx.send(item).await.is_err() {
            return; // the peer is gone
        }
    }
}

/// Send the requested ranges with the hashes that prove them.
async fn encode(
    copies: &[LocalCopy],
    hash: Hash,
    ranges: ChunkRanges,
    mut sender: mpsc::Sender<EncodedItem>,
) {
    let opened = copies.iter().find_map(|copy| match open(&copy.path, hash) {
        Ok(opened) => Some(opened),
        Err(error) => {
            log::warn!("cannot serve {}: {error}", copy.path.display());
            None
        }
    });
    // Failing to send means that nobody is waiting for the result any more.
    let _ = match opened {
        Some((file, outboard)) => {
            traverse_ranges_validated(file, outboard, &ranges, &mut sender).await
        }
        None => {
            let error = io::Error::from(ErrorKind::NotFound);
            sender
                .send(EncodedItem::Error(EncodeError::Io(error)))
                .await
        }
    };
}

/// Open a file and compute its hash tree, which also shows whether it still has
/// the content it was indexed with.
fn open(path: &Path, hash: Hash) -> io::Result<(File, Outboard)> {
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    let reader = BufReader::with_capacity(256 * 1024, &file);
    let outboard = Outboard::create_sized(reader, size, IROH_BLOCK_SIZE)?;
    if Hash::from(outboard.root) != hash {
        let message = "the file changed since the last scan";
        return Err(io::Error::new(ErrorKind::InvalidData, message));
    }
    Ok((file, outboard))
}
