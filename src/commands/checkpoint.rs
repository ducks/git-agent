//! Checkpoint command - captures current state.

use anyhow::{bail, Context, Result};
use git2::{DiffOptions, Repository, StatusOptions};
use serde::Serialize;
use std::path::Path;

use crate::commands::CommandOutput;
use crate::storage::Storage;
use crate::types::Checkpoint;

/// Output from checkpoint command.
#[derive(Debug, Serialize)]
pub struct CheckpointOutput {
    pub ok: bool,
    pub session_id: String,
    pub checkpoint_seq: u32,
    pub tree_sha: String,
    pub files_changed: Vec<String>,
    pub insertions: u32,
    pub deletions: u32,
}

impl CommandOutput for CheckpointOutput {
    fn human(&self) -> String {
        let stats = if self.insertions > 0 || self.deletions > 0 {
            format!(" (+{} -{} in {} files)", self.insertions, self.deletions, self.files_changed.len())
        } else {
            String::new()
        };
        format!(
            "Checkpoint {} created{}\nTree: {}",
            self.checkpoint_seq,
            stats,
            &self.tree_sha[..8.min(self.tree_sha.len())]
        )
    }
}

/// Run the checkpoint command.
pub fn run_checkpoint(
    path: &Path,
    message: Option<&str>,
    rationale: Option<&str>,
) -> Result<CheckpointOutput> {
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

    let session = storage.read_session(&session_id)?;

    // Get current HEAD
    let head = repo.head().context("HEAD not found")?;
    let head_commit = head.peel_to_commit()?;
    let git_head = head_commit.id().to_string();

    // Stage all changes and write tree
    let mut index = repo.index()?;

    // Check what files have changed
    let mut status_opts = StatusOptions::new();
    status_opts.include_untracked(true);
    let statuses = repo.statuses(Some(&mut status_opts))?;

    let mut files_changed = Vec::new();
    for entry in statuses.iter() {
        if let Some(path) = entry.path() {
            files_changed.push(path.to_string());
        }
    }

    // Add all changes to index
    index.add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)?;
    index.write()?;

    // Write tree from index
    let tree_oid = index.write_tree()?;
    let tree_sha = tree_oid.to_string();

    // Calculate diff stats
    let (insertions, deletions) = calculate_diff_stats(&repo, &session.base_commit, tree_oid)?;

    // Get next checkpoint sequence
    let seq = storage.next_checkpoint_seq(&session_id)?;

    // Create checkpoint
    let mut checkpoint = Checkpoint::new(
        seq,
        tree_sha.clone(),
        git_head,
        if seq > 1 { Some(seq - 1) } else { None },
    )
    .with_files(files_changed.clone())
    .with_diff_stats(files_changed.len() as u32, insertions, deletions);

    if let Some(msg) = message {
        checkpoint = checkpoint.with_message(msg);
    }

    if let Some(rat) = rationale {
        checkpoint = checkpoint.with_rationale(rat);
    }

    // Write checkpoint
    storage.write_checkpoint(&session_id, &checkpoint)?;

    // Also write the patch for portability
    let patch = generate_patch(&repo, &session.base_commit, tree_oid)?;
    storage.write_patch(&session_id, seq, &patch)?;

    Ok(CheckpointOutput {
        ok: true,
        session_id,
        checkpoint_seq: seq,
        tree_sha,
        files_changed,
        insertions,
        deletions,
    })
}

/// Calculate diff stats between a base commit and a tree.
fn calculate_diff_stats(repo: &Repository, base_ref: &str, tree_oid: git2::Oid) -> Result<(u32, u32)> {
    let base_obj = repo.revparse_single(base_ref)?;
    let base_commit = base_obj.peel_to_commit()?;
    let base_tree = base_commit.tree()?;

    let new_tree = repo.find_tree(tree_oid)?;

    let mut opts = DiffOptions::new();
    let diff = repo.diff_tree_to_tree(Some(&base_tree), Some(&new_tree), Some(&mut opts))?;

    let stats = diff.stats()?;
    Ok((stats.insertions() as u32, stats.deletions() as u32))
}

/// Generate a unified diff patch.
fn generate_patch(repo: &Repository, base_ref: &str, tree_oid: git2::Oid) -> Result<String> {
    let base_obj = repo.revparse_single(base_ref)?;
    let base_commit = base_obj.peel_to_commit()?;
    let base_tree = base_commit.tree()?;

    let new_tree = repo.find_tree(tree_oid)?;

    let mut opts = DiffOptions::new();
    opts.show_binary(true);

    let diff = repo.diff_tree_to_tree(Some(&base_tree), Some(&new_tree), Some(&mut opts))?;

    let mut patch = Vec::new();
    diff.print(git2::DiffFormat::Patch, |_delta, _hunk, line| {
        patch.extend_from_slice(line.content());
        true
    })?;

    Ok(String::from_utf8_lossy(&patch).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn setup_repo_with_session() -> TempDir {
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
        repo.commit(Some("HEAD"), &sig, &sig, "Initial commit", &tree, &[])
            .unwrap();

        // Initialize git-agent
        let storage = Storage::open(tmp.path()).unwrap();
        storage.init().unwrap();

        // Start session
        crate::commands::run_begin(tmp.path(), "Test goal", None, false).unwrap();

        tmp
    }

    #[test]
    fn test_checkpoint_creates_record() {
        let tmp = setup_repo_with_session();

        // Make a change
        fs::write(tmp.path().join("test.txt"), "Hello").unwrap();

        let output = run_checkpoint(tmp.path(), Some("Added test file"), None).unwrap();

        assert!(output.ok);
        assert_eq!(output.checkpoint_seq, 1);
        assert!(output.files_changed.contains(&"test.txt".to_string()));
    }
}
