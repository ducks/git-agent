//! Session type representing a development session.
//!
//! A session wraps multiple checkpoints around a single task,
//! with a clear base commit and goal.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A development session tracking checkpoints for a specific goal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    /// Unique session identifier (e.g., "feat-cache-20260201T1230")
    pub id: String,

    /// When the session was created
    pub created_at: DateTime<Utc>,

    /// The git commit SHA this session started from
    pub base_commit: String,

    /// The branch name when session started (for reference)
    pub branch: Option<String>,

    /// High-level goal for this session
    pub goal: String,

    /// Current status
    pub status: SessionStatus,
}

/// Status of a session.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SessionStatus {
    /// Session is active and accepting checkpoints
    Active,
    /// Session has been compiled into commits
    Compiled,
    /// Session was abandoned without compiling
    Abandoned,
}

impl Session {
    /// Create a new session.
    pub fn new(id: String, base_commit: String, branch: Option<String>, goal: String) -> Self {
        Self {
            id,
            created_at: Utc::now(),
            base_commit,
            branch,
            goal,
            status: SessionStatus::Active,
        }
    }

    /// Generate a session ID from branch name and timestamp.
    pub fn generate_id(branch: Option<&str>) -> String {
        let timestamp = Utc::now().format("%Y%m%dT%H%M");
        let short_id = &uuid::Uuid::new_v4().to_string()[..6];
        match branch {
            Some(b) => {
                // Sanitize branch name (take last component, limit length)
                let clean = b
                    .rsplit('/')
                    .next()
                    .unwrap_or(b)
                    .chars()
                    .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
                    .take(20)
                    .collect::<String>();
                format!("{}-{}-{}", clean, timestamp, short_id)
            }
            None => format!("session-{}-{}", timestamp, short_id),
        }
    }
}

impl Default for SessionStatus {
    fn default() -> Self {
        Self::Active
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_id_generation() {
        let id = Session::generate_id(Some("feature/add-caching"));
        assert!(id.starts_with("add-caching-"));
        assert!(id.len() > 20);

        let id = Session::generate_id(None);
        assert!(id.starts_with("session-"));
    }

    #[test]
    fn test_session_creation() {
        let session = Session::new(
            "test-session".to_string(),
            "abc123".to_string(),
            Some("main".to_string()),
            "Test goal".to_string(),
        );
        assert_eq!(session.status, SessionStatus::Active);
        assert_eq!(session.base_commit, "abc123");
    }
}
