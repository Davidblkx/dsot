//! Core domain logic, persistence, synchronization, and networking for DSOT.
//!
//! `dsot-core` is intentionally UI-agnostic so it can power `dsot-cli`, future
//! desktop/mobile UIs, headless home nodes, and native platform shells (e.g.,
//! Android Auto via FFI) without coupling domain invariants to any frontend.

#![warn(clippy::print_stdout, clippy::print_stderr)]

pub mod app;
pub mod catalog;
pub mod config;
pub mod error;
pub mod files;
pub mod github;
pub mod logging;
pub mod model;
pub mod musicbrainz;
pub mod network;
mod permissions;
pub mod playback;
pub mod progress;
pub mod storage;
pub mod sync;

pub use error::{DsotError, ErrorKind, Result};

/// Crate version of `dsot-core`.
pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");
