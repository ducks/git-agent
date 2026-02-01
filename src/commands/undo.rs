//! Undo command - restore to a previous checkpoint.

use anyhow::{bail, Context, Result};
use git2::{build::CheckoutBuilder, Repository};
use serde::Serialize;
use std::path::Path;

use crate::commands::CommandOutput;
use crate::storage::Storage;

/// Output from undo command.
#[derive(Debug, Serialize)]
pub struct UndoOutput {
    pub ok: bool,
    pub session_id: String,
    pub from_checkpoint: u32,
    pub to_checkpoint: u32,
    pub tree_sha: String,
    pub files_restored: Vec<String>,
}

impl CommandOutput for UndoOutput {
    fn human(&self) -> String {
        let files = if self.files_restored.is_empty() {
            String::from("(no files changed)")
        } else {
            format!("{} files restored", self.files_restored.len())
        };
        format!(
            "Undone: checkpoint {} -> {}\nTree: {}\n{}",
            self.from_checkpoint,
            self.to_checkpoint,
            &self.tree_sha[..8.min(self.tree_sha.len())],
            files
        )
    }
}

/// Run the undo command.
///
/// Restores the working directory to a previous checkpoint state.
/// Does not delete checkpoint history (checkpoints are append-only).
pub fn run_undo(path: &Path, count: u32) -> Result<UndoOutput> {
    if count == 0 {
        bail!("Count must be at least 1");
    }

    // Open repository
    let repo = Repository::discover(path).context("Not a git repository")?;
    let repo_root = repo.workdir().context("Cannot use bare repository")?;

    // Open storage
    let storage = Storage::open(repo_root)?;
    if !storage.exists() {
        bail!("Not initialized. Run 'git-agent init' first.");
    }

    // Get current session
    let session_id = storage
        .current_session_id()?
        .context("No active session. Run 'git-agent begin' first.")?;

    // Get checkpoint list
    let checkpoints = storage.list_checkpoints(&session_id)?;
    if checkpoints.is_empty() {
        bail!("No checkpoints to undo.");
    }

    let current_seq = *checkpoints.last().unwrap();

    // Calculate target checkpoint
    let target_seq = if count >= current_seq {
        // Undo all the way to base (checkpoint 0 = session base state)
        0
    } else {
        current_seq - count
    };

    // Get the tree SHA to restore
    let (tree_sha, files_to_restore) = if target_seq == 0 {
        // Restore to session base commit
        let session = storage.read_session(&session_id)?;
        let base_commit = repo
            .revparse_single(&session.base_commit)?
            .peel_to_commit()?;
        let tree = base_commit.tree()?;
        (tree.id().to_string(), Vec::new())
    } else {
        let checkpoint = storage.read_checkpoint(&session_id, target_seq)?;
        (checkpoint.tree_sha.clone(), checkpoint.files_changed.clone())
    };

    // Get the tree object
    let tree_oid = git2::Oid::from_str(&tree_sha)?;
    let tree = repo.find_tree(tree_oid)?;

    // Checkout the tree to the working directory
    let mut checkout_opts = CheckoutBuilder::new();
    checkout_opts.force(); // Overwrite local changes
    checkout_opts.remove_untracked(true); // Remove files not in tree

    repo.checkout_tree(tree.as_object(), Some(&mut checkout_opts))
        .context("Failed to checkout tree")?;

    // Update the index to match
    let mut index = repo.index()?;
    index.read_tree(&tree)?;
    index.write()?;

    Ok(UndoOutput {
        ok: true,
        session_id,
        from_checkpoint: current_seq,
        to_checkpoint: target_seq,
        tree_sha,
        files_restored: files_to_restore,
    })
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

        // Create first checkpoint with file a.txt
        fs::write(tmp.path().join("a.txt"), "A content").unwrap();
        crate::commands::run_checkpoint(tmp.path(), Some("Added a.txt"), None).unwrap();

        // Create second checkpoint with file b.txt
        fs::write(tmp.path().join("b.txt"), "B content").unwrap();
        crate::commands::run_checkpoint(tmp.path(), Some("Added b.txt"), None).unwrap();

        tmp
    }

    #[test]
    fn test_undo_one_checkpoint() {
        let tmp = setup_repo_with_checkpoints();

        // Verify b.txt exists before undo
        assert!(tmp.path().join("b.txt").exists());

        let output = run_undo(tmp.path(), 1).unwrap();

        assert!(output.ok);
        assert_eq!(output.from_checkpoint, 2);
        assert_eq!(output.to_checkpoint, 1);

        // b.txt should be gone, a.txt should remain
        assert!(!tmp.path().join("b.txt").exists());
        assert!(tmp.path().join("a.txt").exists());
    }

    #[test]
    fn test_undo_multiple_checkpoints() {
        let tmp = setup_repo_with_checkpoints();

        let output = run_undo(tmp.path(), 2).unwrap();

        assert!(output.ok);
        assert_eq!(output.from_checkpoint, 2);
        assert_eq!(output.to_checkpoint, 0);

        // Both a.txt and b.txt should be gone (back to base)
        assert!(!tmp.path().join("a.txt").exists());
        assert!(!tmp.path().join("b.txt").exists());
        // README.md should still exist (was in initial commit)
        assert!(tmp.path().join("README.md").exists());
    }

    #[test]
    fn test_undo_more_than_available() {
        let tmp = setup_repo_with_checkpoints();

        // Undo 10, but only 2 checkpoints exist - should go to base
        let output = run_undo(tmp.path(), 10).unwrap();

        assert!(output.ok);
        assert_eq!(output.to_checkpoint, 0);
    }

    #[test]
    fn test_undo_zero_fails() {
        let tmp = setup_repo_with_checkpoints();
        let result = run_undo(tmp.path(), 0);
        assert!(result.is_err());
    }
}
