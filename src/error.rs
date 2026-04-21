use thiserror::Error;

#[derive(Error, Debug)]
pub enum LeaderboardError {
    #[error("Missing required configuration: {0}")]
    MissingConfig(String),

    #[error("File operation error on '{path}': {source}")]
    FileOp {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("No Claude projects directory found at {path}. Is Claude Code installed for this user?")]
    MissingProjectsDir { path: String },

    #[error("No local snapshot found at {path}. Run `token-leaderboard ingest` first.")]
    MissingSnapshot { path: String },

    #[error("Invalid identity: {0}")]
    InvalidIdentity(String),

    #[error("Database error: {0}")]
    Database(String),
}

pub type Result<T> = std::result::Result<T, LeaderboardError>;
