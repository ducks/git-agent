//! Storage layer for .agent/ directory.
//!
//! Handles reading and writing session data, checkpoints, and metadata.

use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::types::{Checkpoint, Intent, Session, SCHEMA_VERSION};

/// Directory name for agent storage.
pub const AGENT_DIR: &str = ".agent";

/// Storage manager for .agent/ directory.
pub struct Storage {
    /// Root directory of the repository
    repo_root: PathBuf,

    /// Path to .agent/ directory
    agent_dir: PathBuf,
}

impl Storage {
    /// Open storage for a repository.
    ///
    /// Does not create the .agent/ directory.
    pub fn open(repo_root: impl AsRef<Path>) -> Result<Self> {
        let repo_root = repo_root.as_ref().to_path_buf();
        let agent_dir = repo_root.join(AGENT_DIR);

        Ok(Self {
            repo_root,
            agent_dir,
        })
    }

    /// Check if .agent/ exists.
    pub fn exists(&self) -> bool {
        self.agent_dir.is_dir()
    }

    /// Initialize .agent/ directory structure.
    pub fn init(&self) -> Result<()> {
        if self.exists() {
            bail!(".agent/ already exists. Use --force to reinitialize.");
        }

        // Create directory structure
        fs::create_dir_all(&self.agent_dir)?;
        fs::create_dir_all(self.sessions_dir())?;

        // Write version file
        let version_path = self.agent_dir.join("VERSION");
        fs::write(&version_path, SCHEMA_VERSION)?;

        // Write default config
        let config = StorageConfig::default();
        self.write_config(&config)?;

        Ok(())
    }

    /// Initialize with force (overwrites existing).
    pub fn init_force(&self) -> Result<()> {
        if self.exists() {
            fs::remove_dir_all(&self.agent_dir)?;
        }
        self.init()
    }

    /// Get path to sessions directory.
    pub fn sessions_dir(&self) -> PathBuf {
        self.agent_dir.join("sessions")
    }

    /// Get path to a specific session.
    pub fn session_dir(&self, session_id: &str) -> PathBuf {
        self.sessions_dir().join(session_id)
    }

    /// Get path to checkpoints directory for a session.
    pub fn checkpoints_dir(&self, session_id: &str) -> PathBuf {
        self.session_dir(session_id).join("checkpoints")
    }

    // --- Config ---

    /// Read storage config.
    pub fn read_config(&self) -> Result<StorageConfig> {
        let path = self.agent_dir.join("config.toml");
        if !path.exists() {
            return Ok(StorageConfig::default());
        }
        let content = fs::read_to_string(&path)?;
        toml::from_str(&content).context("Failed to parse config.toml")
    }

    /// Write storage config.
    pub fn write_config(&self, config: &StorageConfig) -> Result<()> {
        let path = self.agent_dir.join("config.toml");
        let content = toml::to_string_pretty(config)?;
        fs::write(&path, content)?;
        Ok(())
    }

    // --- Current session ---

    /// Get the current session ID (if any).
    pub fn current_session_id(&self) -> Result<Option<String>> {
        let path = self.agent_dir.join("current");
        if !path.exists() {
            return Ok(None);
        }
        let content = fs::read_to_string(&path)?.trim().to_string();
        if content.is_empty() {
            Ok(None)
        } else {
            Ok(Some(content))
        }
    }

    /// Set the current session ID.
    pub fn set_current_session(&self, session_id: &str) -> Result<()> {
        let path = self.agent_dir.join("current");
        fs::write(&path, session_id)?;
        Ok(())
    }

    /// Clear the current session.
    pub fn clear_current_session(&self) -> Result<()> {
        let path = self.agent_dir.join("current");
        if path.exists() {
            fs::remove_file(&path)?;
        }
        Ok(())
    }

    // --- Sessions ---

    /// Create a new session.
    pub fn create_session(&self, session: &Session) -> Result<()> {
        let session_dir = self.session_dir(&session.id);
        fs::create_dir_all(&session_dir)?;
        fs::create_dir_all(self.checkpoints_dir(&session.id))?;

        // Write session.json
        self.write_session(session)?;

        // Set as current
        self.set_current_session(&session.id)?;

        Ok(())
    }

    /// Read a session.
    pub fn read_session(&self, session_id: &str) -> Result<Session> {
        let path = self.session_dir(session_id).join("session.json");
        let file = File::open(&path).context("Session not found")?;
        let reader = BufReader::new(file);
        serde_json::from_reader(reader).context("Failed to parse session.json")
    }

    /// Write a session.
    pub fn write_session(&self, session: &Session) -> Result<()> {
        let path = self.session_dir(&session.id).join("session.json");
        let file = File::create(&path)?;
        let writer = BufWriter::new(file);
        serde_json::to_writer_pretty(writer, session)?;
        Ok(())
    }

    /// List all sessions.
    pub fn list_sessions(&self) -> Result<Vec<String>> {
        let sessions_dir = self.sessions_dir();
        if !sessions_dir.exists() {
            return Ok(Vec::new());
        }

        let mut sessions = Vec::new();
        for entry in fs::read_dir(&sessions_dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                if let Some(name) = entry.file_name().to_str() {
                    sessions.push(name.to_string());
                }
            }
        }
        sessions.sort();
        Ok(sessions)
    }

    // --- Checkpoints ---

    /// Get the next checkpoint sequence number for a session.
    pub fn next_checkpoint_seq(&self, session_id: &str) -> Result<u32> {
        let checkpoints = self.list_checkpoints(session_id)?;
        Ok(checkpoints.len() as u32 + 1)
    }

    /// Write a checkpoint.
    pub fn write_checkpoint(&self, session_id: &str, checkpoint: &Checkpoint) -> Result<()> {
        let filename = format!("{:04}.json", checkpoint.seq);
        let path = self.checkpoints_dir(session_id).join(filename);
        let file = File::create(&path)?;
        let writer = BufWriter::new(file);
        serde_json::to_writer_pretty(writer, checkpoint)?;
        Ok(())
    }

    /// Read a checkpoint.
    pub fn read_checkpoint(&self, session_id: &str, seq: u32) -> Result<Checkpoint> {
        let filename = format!("{:04}.json", seq);
        let path = self.checkpoints_dir(session_id).join(filename);
        let file = File::open(&path).context("Checkpoint not found")?;
        let reader = BufReader::new(file);
        serde_json::from_reader(reader).context("Failed to parse checkpoint")
    }

    /// List all checkpoints for a session.
    pub fn list_checkpoints(&self, session_id: &str) -> Result<Vec<u32>> {
        let checkpoints_dir = self.checkpoints_dir(session_id);
        if !checkpoints_dir.exists() {
            return Ok(Vec::new());
        }

        let mut seqs = Vec::new();
        for entry in fs::read_dir(&checkpoints_dir)? {
            let entry = entry?;
            if let Some(name) = entry.file_name().to_str() {
                if name.ends_with(".json") {
                    if let Ok(seq) = name.trim_end_matches(".json").parse::<u32>() {
                        seqs.push(seq);
                    }
                }
            }
        }
        seqs.sort();
        Ok(seqs)
    }

    /// Write a patch file for a checkpoint.
    pub fn write_patch(&self, session_id: &str, seq: u32, patch: &str) -> Result<()> {
        let filename = format!("{:04}.patch", seq);
        let path = self.checkpoints_dir(session_id).join(filename);
        fs::write(&path, patch)?;
        Ok(())
    }

    /// Read a patch file for a checkpoint.
    pub fn read_patch(&self, session_id: &str, seq: u32) -> Result<String> {
        let filename = format!("{:04}.patch", seq);
        let path = self.checkpoints_dir(session_id).join(filename);
        fs::read_to_string(&path).context("Patch file not found")
    }

    // --- Intent ---

    /// Write intent for a session.
    pub fn write_intent(&self, session_id: &str, intent: &Intent) -> Result<()> {
        let path = self.session_dir(session_id).join("intent.json");
        let file = File::create(&path)?;
        let writer = BufWriter::new(file);
        serde_json::to_writer_pretty(writer, intent)?;
        Ok(())
    }

    /// Read intent for a session.
    pub fn read_intent(&self, session_id: &str) -> Result<Option<Intent>> {
        let path = self.session_dir(session_id).join("intent.json");
        if !path.exists() {
            return Ok(None);
        }
        let file = File::open(&path)?;
        let reader = BufReader::new(file);
        let intent = serde_json::from_reader(reader)?;
        Ok(Some(intent))
    }

    /// Get the agent directory path.
    pub fn agent_path(&self) -> &Path {
        &self.agent_dir
    }

    /// Get the repository root path.
    pub fn repo_root(&self) -> &Path {
        &self.repo_root
    }
}

/// Storage configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    /// Schema version
    pub version: u32,

    /// Whether to auto-checkpoint on file writes
    pub auto_checkpoint: bool,

    /// Whether git hooks are installed
    pub hooks_installed: bool,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            version: 1,
            auto_checkpoint: false,
            hooks_installed: false,
        }
    }
}

use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_storage_init() {
        let tmp = TempDir::new().unwrap();
        let storage = Storage::open(tmp.path()).unwrap();

        assert!(!storage.exists());
        storage.init().unwrap();
        assert!(storage.exists());

        // Should fail on second init
        assert!(storage.init().is_err());
    }

    #[test]
    fn test_session_crud() {
        let tmp = TempDir::new().unwrap();
        let storage = Storage::open(tmp.path()).unwrap();
        storage.init().unwrap();

        let session = Session::new(
            "test-session".into(),
            "abc123".into(),
            Some("main".into()),
            "Test goal".into(),
        );

        storage.create_session(&session).unwrap();

        let loaded = storage.read_session("test-session").unwrap();
        assert_eq!(loaded.goal, "Test goal");

        let current = storage.current_session_id().unwrap();
        assert_eq!(current.as_deref(), Some("test-session"));
    }
}
