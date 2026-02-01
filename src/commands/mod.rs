//! CLI commands for git-agent.

mod begin;
mod checkpoint;
mod init;
mod log;
mod status;
mod undo;

pub use begin::*;
pub use checkpoint::*;
pub use init::*;
pub use log::*;
pub use status::*;
pub use undo::*;

use anyhow::Result;
use serde::Serialize;
use std::io::{self, Write};

/// Output format for commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Human,
    Json,
}

/// Trait for command output.
pub trait CommandOutput: Serialize {
    /// Render human-readable output.
    fn human(&self) -> String;
}

/// Print command output in the requested format.
pub fn print_output<T: CommandOutput>(output: &T, format: OutputFormat) -> Result<()> {
    let stdout = io::stdout();
    let mut handle = stdout.lock();

    match format {
        OutputFormat::Human => {
            writeln!(handle, "{}", output.human())?;
        }
        OutputFormat::Json => {
            serde_json::to_writer_pretty(&mut handle, output)?;
            writeln!(handle)?;
        }
    }

    Ok(())
}
