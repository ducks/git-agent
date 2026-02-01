//! Begin command - starts a new development session.

use anyhow::{bail, Context, Result};
use git2::Repository;
use serde::Serialize;
use std::path::Path;

use crate::commands::CommandOutput;
use crate::storage::Storage;
use crate::types::{Intent, Session};

/// Output from begin command.
#[derive(Debug, Serialize)]
pub struct BeginOutput {
    pub ok: bool,
    pub session_id: String,
    pub base_commit: String,
    pub branch: Option<String>,
    pub goal: String,
}

impl CommandOutput for BeginOutput {
    fn human(&self) -> String {
        let mut lines = vec![
            format!("Session started: {}", self.session_id),
            format!("Base commit: {}", &self.base_commit[..8.min(self.base_commit.len())]),
        ];
        if let Some(ref branch) = self.branch {
            lines.push(format!("Branch: {}", branch));
        }
        lines.push(format!("Goal: {}", self.goal));
        lines.join("\n")
    }
}

/// Run the begin command.
pub fn run_begin(
    path: &Path,
    goal: &str,
    base: Option<&str>,
    force: bool,
) -> Result<BeginOutput> {
    // Open repository
    let repo = Repository::discover(path).context("Not a git repository")?;
    let repo_root = repo.workdir().context("Cannot use bare repository")?;

    // Open storage
    let storage = Storage::open(repo_root)?;
    if !storage.exists() {
        bail!("Not initialized. Run 'git-agent init' first.");
    }

    // Check for existing session
    if let Some(current) = storage.current_session_id()? {
        if !force {
            bail!(
                "Session '{}' already active. Use --force to start a new session, or 'git-agent abandon' to end the current one.",
                current
            );
        }
    }

    // Get base commit
    let base_commit = match base {
        Some(rev) => {
            let obj = repo
                .revparse_single(rev)
                .context(format!("Invalid revision: {}", rev))?;
            obj.id().to_string()
        }
        None => {
            let head = repo.head().context("HEAD not found. Make an initial commit first.")?;
            head.peel_to_commit()?.id().to_string()
        }
    };

    // Get current branch name
    let branch = repo
        .head()
        .ok()
        .and_then(|h| h.shorthand().map(String::from));

    // Generate session ID
    let session_id = Session::generate_id(branch.as_deref());

    // Create session
    let session = Session::new(
        session_id.clone(),
        base_commit.clone(),
        branch.clone(),
        goal.to_string(),
    );

    storage.create_session(&session)?;

    // Create initial intent
    let intent = Intent::new(goal);
    storage.write_intent(&session_id, &intent)?;

    Ok(BeginOutput {
        ok: true,
        session_id,
        base_commit,
        branch,
        goal: goal.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn setup_repo_with_commit() -> TempDir {
        let tmp = TempDir::new().unwrap();
        let repo = Repository::init(tmp.path()).unwrap();

        // Configure git user for tests
        let mut config = repo.config().unwrap();
        config.set_str("user.name", "Test User").unwrap();
        config.set_str("user.email", "test@example.com").unwrap();

        // Create initial commit
        let sig = git2::Signature::now("Test User", "test@example.com").unwrap();
        let tree_id = repo.index().unwrap().write_tree().unwrap();
        let tree = repo.find_tree(tree_id).unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, "Initial commit", &tree, &[])
            .unwrap();

        // Initialize git-agent
        let storage = Storage::open(tmp.path()).unwrap();
        storage.init().unwrap();

        tmp
    }

    #[test]
    fn test_begin_creates_session() {
        let tmp = setup_repo_with_commit();
        let output = run_begin(tmp.path(), "Test goal", None, false).unwrap();

        assert!(output.ok);
        assert!(!output.session_id.is_empty());
        assert!(!output.base_commit.is_empty());
        assert_eq!(output.goal, "Test goal");
    }

    #[test]
    fn test_begin_requires_init() {
        let tmp = TempDir::new().unwrap();
        Repository::init(tmp.path()).unwrap();

        let result = run_begin(tmp.path(), "Test", None, false);
        assert!(result.is_err());
    }
}
