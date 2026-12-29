//! Transport-agnostic metadata synchronization engine.
//!
//! Responsible for causal ordering (HLC), diff negotiation, deterministic
//! replay, compaction/snapshots, and forward-compatible schema evolution across
//! paired devices.
