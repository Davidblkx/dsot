//! Peer-first networking built on Iroh and `iroh-blobs`.
//!
//! Connects personal devices directly over QUIC with cryptographic peer
//! identity (`EndpointId`), supports an optional always-on home node, and
//! bridges the transport-agnostic `sync` and `files` layers.
