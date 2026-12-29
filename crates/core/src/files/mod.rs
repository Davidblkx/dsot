//! Digital file indexing and pluggable storage backends.
//!
//! Separates musical metadata (`Recording`) from encoded audio content
//! (`AudioAsset`, identified by BLAKE3 hash and audio properties) and physical
//! locations (`FileLocation`: local disk, peer via `iroh-blobs`, S3, Google Drive).
