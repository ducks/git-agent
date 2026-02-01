//! Status command - shows current session state.

use anyhow::{Context, Result};
use git2::{Repository, StatusOptions};
use serde::Serialize;
use std::path::Path;

use crate::commands::CommandOutput;
use crate::storage::Storage;

/// Output from status command.
#[derive(Debug, Serialize)]
pub struct StatusOutput {
    pub ok: bool,
    pub has_session: bool,
    pub session_id: Option<String>,
    pub goal: Option<String>,
    pub base_commit: Option<String>,
    pub branch: Option<String>,
    pub checkpoint_count: u32,
    pub last_checkpoint: Option<u32>,
    pub dirty: bool,
    pub drift: bool,
    pub drift_message: Option<String>,
}

impl CommandOutput for StatusOutput {
    fn human(&self) -> String {
        if !self.has_session {
            return "No active session. Run 'git-agent begin' to start.".to_string();
        }

        let mut lines = Vec::new();

        if let Some(ref id) = self.session_id {
            lines.push(format!("Session: {}", id));
        }

        if let Some(ref goal) = self.goal {
            lines.push(format!("Goal: {}", goal));
        }

        if let Some(ref branch) = self.branch {
            lines.push(format!("Branch: {}", branch));
        }

        if let Some(ref base) = self.base_commit {
            lines.push(format!("Base: {}", &base[..8.min(base.len())]));
        }

        lines.push(format!("Checkpoints: {}", self.checkpoint_count));

        if self.dirty {
            lines.push("Working tree: dirty".to_string());
        } else {
            lines.push("Working tree: clean".to_string());
        }

        if self.drift {
            lines.push(format!(
                "DRIFT: {}",
                self.drift_message.as_deref().unwrap_or("HEAD has moved")
            ));
        }

        lines.join("\n")
    }
}

/// Run the status command.
pub fn run_status(path: &Path) -> Result<StatusOutput> {
    // Try to open repository
    let repo = match Repository::discover(path) {
        Ok(r) => r,
        Err(_) => {
            return Ok(StatusOutput {
                ok: true,
                has_session: false,
                session_id: None,
                goal: None,
                base_commit: None,
                branch: None,
                checkpoint_count: 0,
                last_checkpoint: None,
                dirty: false,
                drift: false,
                drift_message: Some("Not a git repository".to_string()),
            });
        }
    };

    let repo_root = repo.workdir().context("Cannot use bare repository")?;

    // Check if initialized
    let storage = Storage::open(repo_root)?;
    if !storage.exists() {
        return Ok(StatusOutput {
            ok: true,
            has_session: false,
            session_id: None,
            goal: None,
            base_commit: None,
            branch: None,
            checkpoint_count: 0,
            last_checkpoint: None,
            dirty: false,
            drift: false,
            drift_message: Some("Not initialized. Run 'git-agent init'.".to_string()),
        });
    }

    // Check for current session
    let session_id = storage.current_session_id()?;
    if session_id.is_none() {
        return Ok(StatusOutput {
            ok: true,
            has_session: false,
            session_id: None,
            goal: None,
            base_commit: None,
            branch: None,
            checkpoint_count: 0,
            last_checkpoint: None,
            dirty: false,
            drift: false,
            drift_message: None,
        });
    }

    let session_id = session_id.unwrap();
    let session = storage.read_session(&session_id)?;

    // Get checkpoint count
    let checkpoints = storage.list_checkpoints(&session_id)?;
    let checkpoint_count = checkpoints.len() as u32;
    let last_checkpoint = checkpoints.last().copied();

    // Check for dirty working tree
    let mut status_opts = StatusOptions::new();
    status_opts.include_untracked(true);
    let statuses = repo.statuses(Some(&mut status_opts))?;
    let dirty = !statuses.is_empty();

    // Check for drift (HEAD moved from base)
    let (drift, drift_message) = check_drift(&repo, &session.base_commit)?;

    // Get current branch
    let branch = repo.head().ok().and_then(|h| h.shorthand().map(String::from));

    Ok(StatusOutput {
        ok: true,
        has_session: true,
        session_id: Some(session_id),
        goal: Some(session.goal),
        base_commit: Some(session.base_commit),
        branch,
        checkpoint_count,
        last_checkpoint,
        dirty,
        drift,
        drift_message,
    })
}

/// Check if HEAD has drifted from session base.
fn check_drift(repo: &Repository, base_commit: &str) -> Result<(bool, Option<String>)> {
    let head = match repo.head() {
        Ok(h) => h,
        Err(_) => return Ok((false, None)),
    };

    let head_commit = head.peel_to_commit()?;
    let head_sha = head_commit.id().to_string();

    if head_sha == base_commit {
        return Ok((false, None));
    }

    // HEAD has moved - check if it's an ancestor (simple advance) or diverged
    let base_obj = repo.revparse_single(base_commit)?;
    let base_oid = base_obj.id();

    // Check if base is ancestor of HEAD (HEAD advanced)
    if repo.graph_descendant_of(head_commit.id(), base_oid)? {
        let count = count_commits_between(repo, base_oid, head_commit.id())?;
        return Ok((
            true,
            Some(format!("HEAD advanced by {} commit(s)", count)),
        ));
    }

    // Check if HEAD is ancestor of base (HEAD went backwards)
    if repo.graph_descendant_of(base_oid, head_commit.id())? {
        return Ok((true, Some("HEAD moved backwards (reset?)".to_string())));
    }

    // Diverged completely
    Ok((true, Some("HEAD diverged from base".to_string())))
}

/// Count commits between two points.
fn count_commits_between(repo: &Repository, from: git2::Oid, to: git2::Oid) -> Result<u32> {
    let mut revwalk = repo.revwalk()?;
    revwalk.push(to)?;
    revwalk.hide(from)?;
    Ok(revwalk.count() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_status_no_repo() {
        let tmp = TempDir::new().unwrap();
        let output = run_status(tmp.path()).unwrap();

        assert!(output.ok);
        assert!(!output.has_session);
    }
}
