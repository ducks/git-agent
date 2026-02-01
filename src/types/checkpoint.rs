//! Checkpoint type representing a snapshot of work.
//!
//! Checkpoints are immutable append-only records of state.
//! They reference git tree objects for efficient storage.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A checkpoint capturing a moment in development.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    /// Sequential ID within the session (1, 2, 3...)
    pub seq: u32,

    /// When the checkpoint was created
    pub created_at: DateTime<Utc>,

    /// Git tree SHA for this checkpoint's state
    pub tree_sha: String,

    /// Human-readable message describing what changed
    pub message: Option<String>,

    /// Why this approach was taken (separate from what)
    pub rationale: Option<String>,

    /// Parent checkpoint sequence number (None for first)
    pub parent_seq: Option<u32>,

    /// HEAD commit at the time of capture (for drift detection)
    pub git_head_at_capture: String,

    /// Files changed in this checkpoint
    pub files_changed: Vec<String>,

    /// Diff statistics
    pub diff_stats: Option<DiffStats>,

    /// Tool calls made before this checkpoint
    pub tool_calls: Vec<ToolCall>,

    /// Validation results attached to this checkpoint
    pub validation: Option<ValidationResult>,
}

/// Statistics about the diff from parent checkpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffStats {
    pub files: u32,
    pub insertions: u32,
    pub deletions: u32,
}

/// Record of a tool invocation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    /// Timestamp of the call
    pub timestamp: DateTime<Utc>,

    /// Tool name (e.g., "grep", "Read", "Edit")
    pub tool: String,

    /// Arguments passed to the tool
    pub args: Vec<String>,

    /// Brief summary of the output
    pub summary: Option<String>,
}

/// Result of running a validation command.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationResult {
    /// Name/label for this validation
    pub name: String,

    /// Command that was run
    pub command: String,

    /// Exit code
    pub exit_code: i32,

    /// Pass/fail status
    pub status: ValidationStatus,

    /// Duration in milliseconds
    pub duration_ms: Option<u64>,

    /// Path to stdout file (if saved)
    pub stdout_path: Option<String>,

    /// Path to stderr file (if saved)
    pub stderr_path: Option<String>,
}

/// Validation status.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ValidationStatus {
    Pass,
    Fail,
    Error,
}

impl Checkpoint {
    /// Create a new checkpoint.
    pub fn new(
        seq: u32,
        tree_sha: String,
        git_head: String,
        parent_seq: Option<u32>,
    ) -> Self {
        Self {
            seq,
            created_at: Utc::now(),
            tree_sha,
            message: None,
            rationale: None,
            parent_seq,
            git_head_at_capture: git_head,
            files_changed: Vec::new(),
            diff_stats: None,
            tool_calls: Vec::new(),
            validation: None,
        }
    }

    /// Set the message for this checkpoint.
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Set the rationale for this checkpoint.
    pub fn with_rationale(mut self, rationale: impl Into<String>) -> Self {
        self.rationale = Some(rationale.into());
        self
    }

    /// Set files changed.
    pub fn with_files(mut self, files: Vec<String>) -> Self {
        self.files_changed = files;
        self
    }

    /// Set diff stats.
    pub fn with_diff_stats(mut self, files: u32, insertions: u32, deletions: u32) -> Self {
        self.diff_stats = Some(DiffStats {
            files,
            insertions,
            deletions,
        });
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_checkpoint_creation() {
        let cp = Checkpoint::new(1, "abc123".into(), "def456".into(), None)
            .with_message("Initial structure")
            .with_files(vec!["src/main.rs".into()]);

        assert_eq!(cp.seq, 1);
        assert_eq!(cp.message.as_deref(), Some("Initial structure"));
        assert_eq!(cp.files_changed, vec!["src/main.rs"]);
        assert!(cp.parent_seq.is_none());
    }

    #[test]
    fn test_checkpoint_chain() {
        let _cp1 = Checkpoint::new(1, "abc".into(), "head1".into(), None);
        let cp2 = Checkpoint::new(2, "def".into(), "head1".into(), Some(1));

        assert_eq!(cp2.parent_seq, Some(1));
    }
}
