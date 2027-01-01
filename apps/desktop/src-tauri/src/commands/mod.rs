//! What the interface can call. All of it is done by [`dsot_core::app::App`].

pub mod albums;
pub mod app;
pub mod artists;
pub mod catalog;
pub mod composers;
pub mod devices;
pub mod editions;
pub mod github;
pub mod inbox;
pub mod library;
pub mod playback;
pub mod playlists;
pub mod queues;
pub mod storage;
pub mod tasks;
pub mod updater;

use tauri::State;

use crate::error::CommandResult;
use crate::state::DesktopState;

type Desktop<'a> = State<'a, DesktopState>;
