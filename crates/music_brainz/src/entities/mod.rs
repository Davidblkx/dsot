#[macro_use]
mod macros;

pub mod area;
pub mod artist;
pub mod genre;
pub mod recording;
pub mod release;
pub mod release_group;
pub mod work;

pub use area::Area;
pub use artist::Artist;
pub use genre::Genre;
pub use recording::Recording;
pub use release::Release;
pub use release_group::ReleaseGroup;
pub use work::Work;
