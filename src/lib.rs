//! git-agent: Agent-native layer on top of git.
//!
//! This library provides checkpoint-based development workflows for AI agents.
//! It maintains a shadow history in `.agent/` that can be compiled into clean
//! git commits.
//!
//! # Key Concepts
//!
//! - **Session**: A development session with a clear goal and base commit
//! - **Checkpoint**: An immutable snapshot of work (references git tree objects)
//! - **Intent**: The "why" behind changes (goals, assumptions, acceptance criteria)
//!
//! # Usage
//!
//! ```bash
//! git-agent init                    # Initialize in a git repository
//! git-agent begin "Fix bug #123"    # Start a session
//! git-agent checkpoint -m "msg"     # Create checkpoint
//! git-agent status                  # Show current state
//! git-agent log                     # List checkpoints
//! git-agent compile                 # Plan commits from checkpoints
//! git-agent squash                  # Execute commit plan
//! ```

pub mod commands;
pub mod storage;
pub mod types;

pub use commands::{CommandOutput, OutputFormat};
pub use storage::Storage;
pub use types::{Checkpoint, Intent, Session};
