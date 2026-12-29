pub(crate) mod utils;
pub(crate) mod operations;

pub mod entities;
pub mod model;
pub mod error;

pub use utils::base_url::init_base_url;
pub use utils::user_agent::init_user_agent;
