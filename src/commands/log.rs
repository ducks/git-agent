//! Log command - shows checkpoint history.

use anyhow::{bail, Context, Result};
use git2::Repository;
use serde::Serialize;
use std::path::Path;

use crate::commands::CommandOutput;
use crate::storage::Storage;
use crate::types::Checkpoint;

/// Output from log command.
#[derive(Debug, Serialize)]
pub struct LogOutput {
    pub ok: bool,
    pub session_id: String,
    pub checkpoints: Vec<CheckpointSummary>,
}

/// Summary of a checkpoint for display.
#[derive(Debug, Serialize)]
pub struct CheckpointSummary {
    pub seq: u32,
    pub timestamp: String,
    pub message: Option<String>,
    pub files_count: usize,
    pub insertions: u32,
    pub deletions: u32,
}

impl CommandOutput for LogOutput {
    fn human(&self) -> String {
        if self.checkpoints.is_empty() {
            return format!("Session: {}\nNo checkpoints yet.", self.session_id);
        }

        let mut lines = vec![format!("Session: {}", self.session_id), String::new()];

        for cp in &self.checkpoints {
            let stats = format!("+{} -{}", cp.insertions, cp.deletions);
            let msg = cp.message.as_deref().unwrap_or("(no message)");
            lines.push(format!(
                "{:3}. {} {} [{}] {}",
                cp.seq,
                &cp.timestamp[..16], // Truncate timestamp
                stats,
                cp.files_count,
                msg
            ));
        }

        lines.join("\n")
    }
}

/// Run the log command.
pub fn run_log(path: &Path, limit: Option<usize>, _show_all_sessions: bool) -> Result<LogOutput> {
    // Open repository
    let repo = Repository::discover(path).context("Not a git repository")?;
    let repo_root = repo.workdir().context("Cannot use bare repository")?;

    // Open storage
    let storage = Storage::open(repo_root)?;
    if !storage.exists() {
        bail!("Not initialized. Run 'git-agent init' first.");
    }

    // Get session
    let session_id = storage
        .current_session_id()?
        .context("No active session. Run 'git-agent begin' first.")?;

    // Get checkpoints
    let checkpoint_seqs = storage.list_checkpoints(&session_id)?;

    let mut checkpoints = Vec::new();
    for seq in checkpoint_seqs.iter().rev() {
        if let Some(limit) = limit {
            if checkpoints.len() >= limit {
                break;
            }
        }

        let cp = storage.read_checkpoint(&session_id, *seq)?;
        checkpoints.push(checkpoint_to_summary(&cp));
    }

    // Reverse to show oldest first
    checkpoints.reverse();

    Ok(LogOutput {
        ok: true,
        session_id,
        checkpoints,
    })
}

fn checkpoint_to_summary(cp: &Checkpoint) -> CheckpointSummary {
    let (insertions, deletions) = cp
        .diff_stats
        .as_ref()
        .map(|s| (s.insertions, s.deletions))
        .unwrap_or((0, 0));

    CheckpointSummary {
        seq: cp.seq,
        timestamp: cp.created_at.to_rfc3339(),
        message: cp.message.clone(),
        files_count: cp.files_changed.len(),
        insertions,
        deletions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn setup_repo_with_checkpoints() -> TempDir {
        let tmp = TempDir::new().unwrap();
        let repo = Repository::init(tmp.path()).unwrap();

        // Configure git user for tests
        let mut config = repo.config().unwrap();
        config.set_str("user.name", "Test User").unwrap();
        config.set_str("user.email", "test@example.com").unwrap();

        // Create initial commit
        fs::write(tmp.path().join("README.md"), "# Test").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("README.md")).unwrap();
        index.write().unwrap();

        let tree_id = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_id).unwrap();
        let sig = git2::Signature::now("Test User", "test@example.com").unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, "Initial", &tree, &[])
            .unwrap();

        // Initialize and start session
        let storage = Storage::open(tmp.path()).unwrap();
        storage.init().unwrap();
        crate::commands::run_begin(tmp.path(), "Test", None, false).unwrap();

        // Create checkpoints
        fs::write(tmp.path().join("a.txt"), "A").unwrap();
        crate::commands::run_checkpoint(tmp.path(), Some("Added a.txt"), None).unwrap();

        fs::write(tmp.path().join("b.txt"), "B").unwrap();
        crate::commands::run_checkpoint(tmp.path(), Some("Added b.txt"), None).unwrap();

        tmp
    }

    #[test]
    fn test_log_shows_checkpoints() {
        let tmp = setup_repo_with_checkpoints();
        let output = run_log(tmp.path(), None, false).unwrap();

        assert!(output.ok);
        assert_eq!(output.checkpoints.len(), 2);
        assert_eq!(output.checkpoints[0].message.as_deref(), Some("Added a.txt"));
        assert_eq!(output.checkpoints[1].message.as_deref(), Some("Added b.txt"));
    }

    #[test]
    fn test_log_respects_limit() {
        let tmp = setup_repo_with_checkpoints();
        let output = run_log(tmp.path(), Some(1), false).unwrap();

        assert_eq!(output.checkpoints.len(), 1);
    }
}
