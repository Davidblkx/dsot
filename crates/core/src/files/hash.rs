//! Streaming BLAKE3 hashing of files.

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use crate::error::{DsotError, Result};
use crate::storage::is_blake3;

const BUFFER_BYTES: usize = 64 * 1024;

/// Hashes are used to build paths, so anything else must be refused.
pub(super) fn check(blake3: &str) -> Result<()> {
    if is_blake3(blake3) {
        return Ok(());
    }
    Err(DsotError::InvalidHash(blake3.to_string()))
}

pub(super) fn hash_file(path: &Path) -> Result<String> {
    copy_hashing(path, &mut std::io::sink())
}

/// Copy a file into `target` and return the hash of its content.
pub(super) fn copy_hashing(path: &Path, target: &mut impl Write) -> Result<String> {
    let mut file = File::open(path).map_err(DsotError::io(path))?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0; BUFFER_BYTES];
    loop {
        let read = file.read(&mut buffer).map_err(DsotError::io(path))?;
        if read == 0 {
            return Ok(hasher.finalize().to_hex().to_string());
        }
        hasher.update(&buffer[..read]);
        target
            .write_all(&buffer[..read])
            .map_err(DsotError::io(path))?;
    }
}

pub(super) fn expect(expected: &str, actual: String) -> Result<()> {
    if expected == actual {
        return Ok(());
    }
    Err(DsotError::HashMismatch {
        expected: expected.to_string(),
        actual,
    })
}
