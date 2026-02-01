//! Core types for git-agent.

mod checkpoint;
mod intent;
mod session;

pub use checkpoint::*;
pub use intent::*;
pub use session::*;

/// Schema version for storage format compatibility.
pub const SCHEMA_VERSION: &str = "1";
