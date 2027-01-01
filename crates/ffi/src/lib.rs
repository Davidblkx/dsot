//! DSOT for apps that are not written in Rust, like the one for Android.
//!
//! [`DsotApp`] wraps [`dsot_core::app::App`]. Its methods block, so call them
//! from a background thread. See `scripts/build-android-ffi.sh`.

uniffi::setup_scaffolding!();

mod albums;
#[cfg(target_os = "android")]
mod android;
mod app;
mod artists;
mod catalog;
mod composers;
mod config;
mod dangling;
mod devices;
mod editions;
mod error;
mod github;
mod import;
mod inbox;
mod library;
mod logging;
mod mirror;
mod playback;
mod playlists;
mod queues;
mod records;
mod storage;
mod tasks;

pub use albums::*;
pub use app::{DsotApp, core_version};
pub use artists::*;
pub use catalog::*;
pub use composers::*;
pub use dangling::*;
pub use devices::*;
pub use editions::*;
pub use error::FfiError;
pub use github::*;
pub use import::*;
pub use inbox::*;
pub use logging::init_logging;
pub use mirror::*;
pub use playback::*;
pub use playlists::*;
pub use queues::*;
pub use records::*;
pub use storage::*;
pub use tasks::*;
