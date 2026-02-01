//! Init command - creates .agent/ directory.

use anyhow::{Context, Result};
use git2::Repository;
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use crate::commands::CommandOutput;
use crate::storage::{Storage, AGENT_DIR};

/// Output from init command.
#[derive(Debug, Serialize)]
pub struct InitOutput {
    pub ok: bool,
    pub message: String,
    pub agent_dir: String,
    pub hooks_installed: bool,
}

impl CommandOutput for InitOutput {
    fn human(&self) -> String {
        let mut lines = vec![self.message.clone()];
        if self.hooks_installed {
            lines.push("Git hooks installed.".to_string());
        }
        lines.join("\n")
    }
}

/// Run the init command.
pub fn run_init(path: &Path, force: bool, install_hooks: bool) -> Result<InitOutput> {
    // Verify we're in a git repository
    let repo = Repository::discover(path).context(
        "Not a git repository. Run 'git init' first or navigate to a git repository.",
    )?;

    let repo_root = repo
        .workdir()
        .context("Cannot initialize in a bare repository")?;

    let storage = Storage::open(repo_root)?;

    // Initialize storage
    if force {
        storage.init_force()?;
    } else {
        storage.init()?;
    }

    // Add .agent/ to .git/info/exclude
    add_to_git_exclude(&repo)?;

    // Install git hooks if requested
    let hooks_installed = if install_hooks {
        install_git_hooks(&repo)?;
        true
    } else {
        false
    };

    // Update config
    let mut config = storage.read_config()?;
    config.hooks_installed = hooks_installed;
    storage.write_config(&config)?;

    Ok(InitOutput {
        ok: true,
        message: format!("Initialized {} in {}", AGENT_DIR, repo_root.display()),
        agent_dir: storage.agent_path().display().to_string(),
        hooks_installed,
    })
}

/// Add .agent/ to .git/info/exclude (local gitignore).
fn add_to_git_exclude(repo: &Repository) -> Result<()> {
    let git_dir = repo.path();
    let exclude_path = git_dir.join("info").join("exclude");

    // Ensure info directory exists
    if let Some(parent) = exclude_path.parent() {
        fs::create_dir_all(parent)?;
    }

    // Check if already excluded
    if exclude_path.exists() {
        let content = fs::read_to_string(&exclude_path)?;
        if content.lines().any(|line| line.trim() == AGENT_DIR) {
            return Ok(()); // Already excluded
        }
    }

    // Append to exclude file
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&exclude_path)?;

    writeln!(file, "\n# git-agent storage")?;
    writeln!(file, "{}", AGENT_DIR)?;

    Ok(())
}

/// Install git hooks for git-agent integration.
fn install_git_hooks(repo: &Repository) -> Result<()> {
    let hooks_dir = repo.path().join("hooks");
    fs::create_dir_all(&hooks_dir)?;

    // Post-commit hook: auto-checkpoint on manual commits
    let post_commit = hooks_dir.join("post-commit");
    let post_commit_content = r#"#!/usr/bin/env bash
# git-agent post-commit hook
# Auto-checkpoint when user makes manual git commits

if command -v git-agent &> /dev/null; then
    # Only checkpoint if we have an active session
    if git-agent status --json 2>/dev/null | grep -q '"has_session": true'; then
        git-agent checkpoint --message "manual: $(git log -1 --pretty=%s)" 2>/dev/null || true
    fi
fi
"#;

    write_hook(&post_commit, post_commit_content)?;

    // Post-checkout hook: warn about drift
    let post_checkout = hooks_dir.join("post-checkout");
    let post_checkout_content = r#"#!/usr/bin/env bash
# git-agent post-checkout hook
# Warn if checkout causes drift from session base

if command -v git-agent &> /dev/null; then
    status=$(git-agent status --json 2>/dev/null)
    if echo "$status" | grep -q '"drift": true'; then
        echo "git-agent: Warning - HEAD has moved. Run 'git-agent sync' to reconcile."
    fi
fi
"#;

    write_hook(&post_checkout, post_checkout_content)?;

    Ok(())
}

/// Write a hook file and make it executable.
fn write_hook(path: &Path, content: &str) -> Result<()> {
    // Don't overwrite existing hooks
    if path.exists() {
        let existing = fs::read_to_string(path)?;
        if !existing.contains("git-agent") {
            // Append to existing hook
            let mut file = OpenOptions::new().append(true).open(path)?;
            writeln!(file, "\n{}", content)?;
        }
    } else {
        fs::write(path, content)?;
    }

    // Make executable on Unix
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path)?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn setup_git_repo() -> TempDir {
        let tmp = TempDir::new().unwrap();
        Repository::init(tmp.path()).unwrap();
        tmp
    }

    #[test]
    fn test_init_creates_agent_dir() {
        let tmp = setup_git_repo();
        let output = run_init(tmp.path(), false, false).unwrap();

        assert!(output.ok);
        assert!(tmp.path().join(".agent").is_dir());
        assert!(tmp.path().join(".agent/config.toml").exists());
    }

    #[test]
    fn test_init_adds_to_exclude() {
        let tmp = setup_git_repo();
        run_init(tmp.path(), false, false).unwrap();

        let exclude_path = tmp.path().join(".git/info/exclude");
        let content = fs::read_to_string(exclude_path).unwrap();
        assert!(content.contains(".agent"));
    }
}
