//! Source-neutral contracts shared by OpenStream and its extensions.

mod contract;
pub mod recipe;
mod types;

pub use contract::*;
pub use types::*;

/// Version of the extension contract, independent of the application version.
pub const EXTENSION_API_VERSION: &str = "1.0.0";
