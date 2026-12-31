//! Imports folders of audio files album by album.
//!
//! Files are grouped into albums, matched to a release of any
//! [`CatalogProvider`](crate::catalog::CatalogProvider), and copied to where
//! the layout of a managed volume wants them. Albums that cannot be matched
//! with confidence are left alone and queued in the inbox.

mod align;
mod commit;
mod entries;
mod fallback;
mod group;
mod inbox;
mod named;
mod pipeline;
mod pressing;
mod score;
mod target;

pub use commit::{ImportStatus, ImportedAlbum, ImportedFile};
pub use fallback::match_album_group_in_chain;
pub use group::{AlbumGroup, GroupingReport, ProbedFile, group_directory};
pub use inbox::WaitingAlbum;
pub use pipeline::{
    ImportMode, ImportOptions, ImportReport, InboxRoutedAlbum, import_directory,
    import_directory_watched,
};
pub use score::{
    DEFAULT_MIN_CONFIDENCE, MIN_RUNNER_UP_MARGIN, MatchDecision, ScoredCandidate,
    match_album_group, score_release,
};
