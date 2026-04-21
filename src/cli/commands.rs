use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "token-leaderboard")]
#[command(about = "A private Claude Code token usage leaderboard for small teams", long_about = None)]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    /// Short identifier for this teammate (e.g. "walid"). Stored as the `user` column.
    #[arg(long, env = "TOKEN_LEADERBOARD_USER", global = true)]
    pub user: Option<String>,

    /// Directory where the local snapshot cache is stored
    #[arg(long, env = "TOKEN_LEADERBOARD_DATA_DIR", global = true)]
    pub data_dir: Option<PathBuf>,

    /// Turso / libSQL database URL (https://<db>-<org>.turso.io)
    #[arg(long, env = "DATABASE_URL", global = true)]
    pub database_url: Option<String>,

    /// Turso / libSQL auth token
    #[arg(long, env = "DATABASE_AUTH_TOKEN", global = true)]
    pub database_auth_token: Option<String>,

    /// Path to ~/.claude/projects (override for testing)
    #[arg(long, env = "CLAUDE_PROJECTS_DIR", global = true)]
    pub claude_projects_dir: Option<PathBuf>,

    /// Enable verbose logging
    #[arg(long, short = 'v', global = true)]
    pub verbose: bool,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Parse ~/.claude/projects/*.jsonl and write a local snapshot cache
    Ingest,

    /// Upload the local snapshot to the shared database
    Push,

    /// Ingest + push in one step
    Sync,

    /// Print a stdout table of every teammate's totals (reads from the database)
    Report,

    /// Apply the schema to the configured database (idempotent)
    Migrate,

    /// Show current configuration
    Config,
}
