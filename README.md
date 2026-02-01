# git-agent

Agent-native layer on top of git for checkpoint-based development.

## Overview

git-agent is a CLI tool that provides checkpoint-based development workflows for
AI agents. It maintains a shadow history in `.agent/` that tracks every state
change, which can later be compiled into clean git commits.

Key concepts:
- **Session**: A development session with a clear goal and base commit
- **Checkpoint**: An immutable snapshot of work (references git tree objects)
- **Intent**: The "why" behind changes (goals, assumptions, acceptance criteria)

## Installation

```bash
cargo install --path .
```

Or with nix:

```bash
nix-shell --run "cargo build --release"
```

## Usage

```bash
# Initialize in a git repository
git-agent init

# Start a development session
git-agent begin "Fix bug #123"

# Create checkpoints as you work
git-agent checkpoint -m "Initial fix attempt"
git-agent checkpoint -m "Added tests"
git-agent checkpoint -m "Fixed edge case"

# Check current status
git-agent status

# View checkpoint history
git-agent log

# Undo to previous checkpoint (restores files)
git-agent undo        # Undo last checkpoint
git-agent undo 2      # Undo last 2 checkpoints

# Compile checkpoints into commits (not yet implemented)
git-agent compile
git-agent squash
```

## Commands

| Command | Description |
|---------|-------------|
| `init` | Initialize .agent/ directory |
| `begin` | Start a new development session |
| `checkpoint` | Create a checkpoint of current state |
| `status` | Show current session status |
| `log` | Show checkpoint history |
| `undo` | Restore working directory to a previous checkpoint |
| `compile` | Generate commit plan from checkpoints (not yet implemented) |
| `squash` | Execute commit plan (not yet implemented) |
| `pr` | Generate PR description (not yet implemented) |
| `sync` | Reconcile after raw git commands (not yet implemented) |
| `abandon` | Abandon current session (not yet implemented) |

## Output Formats

All commands support JSON output with the `--json` flag:

```bash
git-agent status --json
```

Human-readable output is the default.

## Storage

git-agent stores its state in `.agent/` alongside `.git/`. This directory is
automatically added to `.git/info/exclude` to avoid polluting the repository.

```
.agent/
├── VERSION
├── config.toml
├── current               # Current session ID
└── sessions/
    └── <session-id>/
        ├── session.json  # Session metadata
        ├── intent.json   # Intent/goal metadata
        └── checkpoints/
            ├── 0001.json  # Checkpoint metadata
            ├── 0001.patch # Unified diff
            └── ...
```

## Design Philosophy

This tool was designed through a debate between multiple AI models (Claude,
Codex, Gemini, Ollama) about what an agent-native version control layer should
look like. Key design decisions:

1. **Layer on git, not replace it**: Use git's content-addressed storage while
   providing agent-friendly interfaces
2. **Checkpoints are immutable**: Append-only history for safety
3. **Intent is first-class**: Track the "why" alongside the "what"
4. **JSON output for agents**: Machine-readable by default
5. **No daemon**: Stateless CLI that reads/writes files
6. **Git compatibility**: Never breaks raw git usage

## License

MIT
