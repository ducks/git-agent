//! git-agent CLI entrypoint.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Parser, Subcommand};

use git_agent::commands::{
    print_output, run_begin, run_checkpoint, run_init, run_log, run_status, run_undo, OutputFormat,
};

#[derive(Parser)]
#[command(name = "git-agent")]
#[command(about = "Agent-native layer on top of git for checkpoint-based development")]
#[command(version)]
struct Cli {
    /// Output format
    #[arg(long, global = true)]
    json: bool,

    /// Human-readable output (default)
    #[arg(long, global = true)]
    human: bool,

    /// Working directory
    #[arg(short = 'C', long, global = true)]
    directory: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Initialize git-agent in a repository
    Init {
        /// Force reinitialization (removes existing .agent/)
        #[arg(long)]
        force: bool,

        /// Install git hooks for integration
        #[arg(long)]
        hooks: bool,
    },

    /// Start a new development session
    #[command(alias = "start")]
    Begin {
        /// Goal/intent for this session
        goal: String,

        /// Base commit to start from (default: HEAD)
        #[arg(long)]
        base: Option<String>,

        /// Force start even if session exists
        #[arg(long)]
        force: bool,
    },

    /// Create a checkpoint of current state
    #[command(alias = "cp")]
    Checkpoint {
        /// Message describing what changed
        #[arg(short, long)]
        message: Option<String>,

        /// Rationale for this approach
        #[arg(long)]
        rationale: Option<String>,
    },

    /// Show current session status
    Status,

    /// Show checkpoint history
    Log {
        /// Limit number of checkpoints shown
        #[arg(short, long)]
        limit: Option<usize>,
    },

    /// Undo to previous checkpoint
    Undo {
        /// Number of checkpoints to undo
        #[arg(default_value = "1")]
        count: u32,
    },

    /// Compile checkpoints into commit plan
    Compile {
        /// Strategy for grouping checkpoints
        #[arg(long, default_value = "single")]
        strategy: String,

        /// Open plan in editor
        #[arg(long)]
        edit: bool,
    },

    /// Execute commit plan
    Squash {
        /// Target branch for commits
        #[arg(long)]
        branch: Option<String>,
    },

    /// Generate PR description
    Pr,

    /// Reconcile after raw git commands
    Sync {
        /// Rebase session onto new HEAD
        #[arg(long)]
        rebase: bool,
    },

    /// Abandon current session
    Abandon {
        /// Also reset working tree to base
        #[arg(long)]
        hard: bool,
    },

    /// Set or update intent
    Intent {
        /// Intent text
        text: Option<String>,
    },

    /// Run validation and record result
    Validate {
        /// Command to run
        #[arg(short, long)]
        cmd: String,

        /// Name/label for this validation
        #[arg(long)]
        name: Option<String>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    let format = if cli.json {
        OutputFormat::Json
    } else {
        OutputFormat::Human
    };

    let cwd = cli.directory.unwrap_or_else(|| std::env::current_dir().unwrap());

    let result = run_command(cli.command, &cwd, format);

    match result {
        Ok(code) => code,
        Err(e) => {
            if format == OutputFormat::Json {
                let error = serde_json::json!({
                    "ok": false,
                    "error": e.to_string()
                });
                eprintln!("{}", serde_json::to_string_pretty(&error).unwrap());
            } else {
                eprintln!("Error: {}", e);
            }
            ExitCode::from(1)
        }
    }
}

fn run_command(command: Command, cwd: &PathBuf, format: OutputFormat) -> Result<ExitCode> {
    match command {
        Command::Init { force, hooks } => {
            let output = run_init(cwd, force, hooks)?;
            print_output(&output, format)?;
            Ok(ExitCode::SUCCESS)
        }

        Command::Begin { goal, base, force } => {
            let output = run_begin(cwd, &goal, base.as_deref(), force)?;
            print_output(&output, format)?;
            Ok(ExitCode::SUCCESS)
        }

        Command::Checkpoint { message, rationale } => {
            let output = run_checkpoint(cwd, message.as_deref(), rationale.as_deref())?;
            print_output(&output, format)?;
            Ok(ExitCode::SUCCESS)
        }

        Command::Status => {
            let output = run_status(cwd)?;
            print_output(&output, format)?;
            if output.drift {
                Ok(ExitCode::from(2)) // Drift requires action
            } else {
                Ok(ExitCode::SUCCESS)
            }
        }

        Command::Log { limit } => {
            let output = run_log(cwd, limit, false)?;
            print_output(&output, format)?;
            Ok(ExitCode::SUCCESS)
        }

        Command::Undo { count } => {
            let output = run_undo(&cwd, count)?;
            print_output(&output, format)?;
            Ok(ExitCode::SUCCESS)
        }

        Command::Compile {
            strategy: _,
            edit: _,
        } => {
            eprintln!("Not yet implemented: compile");
            Ok(ExitCode::from(1))
        }

        Command::Squash { branch: _ } => {
            eprintln!("Not yet implemented: squash");
            Ok(ExitCode::from(1))
        }

        Command::Pr => {
            eprintln!("Not yet implemented: pr");
            Ok(ExitCode::from(1))
        }

        Command::Sync { rebase: _ } => {
            eprintln!("Not yet implemented: sync");
            Ok(ExitCode::from(1))
        }

        Command::Abandon { hard: _ } => {
            eprintln!("Not yet implemented: abandon");
            Ok(ExitCode::from(1))
        }

        Command::Intent { text: _ } => {
            eprintln!("Not yet implemented: intent");
            Ok(ExitCode::from(1))
        }

        Command::Validate { cmd: _, name: _ } => {
            eprintln!("Not yet implemented: validate");
            Ok(ExitCode::from(1))
        }
    }
}
