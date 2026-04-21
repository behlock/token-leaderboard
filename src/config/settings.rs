use crate::cli::Cli;
use crate::error::{LeaderboardError, Result};
use std::path::{Path, PathBuf};

fn default_data_dir() -> PathBuf {
    PathBuf::from("~/.local/share/token-leaderboard")
}

fn default_claude_projects_dir() -> PathBuf {
    PathBuf::from("~/.claude/projects")
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub user: Option<String>,
    pub data_dir: PathBuf,
    pub database_url: Option<String>,
    pub database_auth_token: Option<String>,
    pub claude_projects_dir: PathBuf,
}

impl Settings {
    pub fn load() -> Result<Self> {
        dotenvy::dotenv().ok();

        Ok(Settings {
            user: std::env::var("TOKEN_LEADERBOARD_USER").ok(),
            data_dir: std::env::var("TOKEN_LEADERBOARD_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| default_data_dir()),
            database_url: std::env::var("DATABASE_URL").ok(),
            database_auth_token: std::env::var("DATABASE_AUTH_TOKEN").ok(),
            claude_projects_dir: std::env::var("CLAUDE_PROJECTS_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|_| default_claude_projects_dir()),
        })
    }

    pub fn with_overrides(mut self, cli: &Cli) -> Self {
        if let Some(ref u) = cli.user {
            self.user = Some(u.clone());
        }
        if let Some(ref p) = cli.data_dir {
            self.data_dir = p.clone();
        }
        if let Some(ref u) = cli.database_url {
            self.database_url = Some(u.clone());
        }
        if let Some(ref t) = cli.database_auth_token {
            self.database_auth_token = Some(t.clone());
        }
        if let Some(ref p) = cli.claude_projects_dir {
            self.claude_projects_dir = p.clone();
        }
        self
    }

    pub fn resolved_data_dir(&self) -> PathBuf {
        Self::expand_path(&self.data_dir)
    }

    pub fn resolved_claude_projects_dir(&self) -> PathBuf {
        Self::expand_path(&self.claude_projects_dir)
    }

    /// Full path to the local snapshot cache.
    pub fn snapshot_path(&self) -> PathBuf {
        self.resolved_data_dir().join("sessions.json")
    }

    /// Validated identity string, suitable for use as a DB value.
    pub fn required_user(&self) -> Result<String> {
        let raw = self
            .user
            .as_deref()
            .ok_or_else(|| LeaderboardError::MissingConfig("TOKEN_LEADERBOARD_USER".to_string()))?;
        sanitize_user(raw)
    }

    pub fn required_database(&self) -> Result<(String, String)> {
        let url = self
            .database_url
            .clone()
            .ok_or_else(|| LeaderboardError::MissingConfig("DATABASE_URL".to_string()))?;
        let token = self
            .database_auth_token
            .clone()
            .ok_or_else(|| LeaderboardError::MissingConfig("DATABASE_AUTH_TOKEN".to_string()))?;
        Ok((url, token))
    }

    pub fn expand_path(path: &Path) -> PathBuf {
        let path_str = path.to_string_lossy();
        if path_str == "~" {
            if let Some(home) = dirs::home_dir() {
                return home;
            }
        } else if let Some(suffix) = path_str.strip_prefix("~/") {
            if let Some(home) = dirs::home_dir() {
                return home.join(suffix);
            }
        }
        path.to_path_buf()
    }
}

fn sanitize_user(user: &str) -> Result<String> {
    let trimmed = user.trim();
    if trimmed.is_empty() {
        return Err(LeaderboardError::InvalidIdentity(
            "user identifier is empty".to_string(),
        ));
    }
    let ok = trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.');
    if !ok {
        return Err(LeaderboardError::InvalidIdentity(format!(
            "'{}' contains disallowed characters (use [a-zA-Z0-9._-])",
            trimmed
        )));
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_path_tilde_slash() {
        let expanded = Settings::expand_path(&PathBuf::from("~/foo"));
        assert_eq!(expanded, dirs::home_dir().unwrap().join("foo"));
    }

    #[test]
    fn expand_path_absolute_unchanged() {
        let p = PathBuf::from("/tmp/x");
        assert_eq!(Settings::expand_path(&p), p);
    }

    #[test]
    fn sanitize_user_allows_alnum_and_dashes() {
        assert_eq!(sanitize_user("walid").unwrap(), "walid");
        assert_eq!(sanitize_user("walid-b").unwrap(), "walid-b");
        assert_eq!(sanitize_user("walid.behlock").unwrap(), "walid.behlock");
    }

    #[test]
    fn sanitize_user_rejects_slashes_and_empty() {
        assert!(sanitize_user("").is_err());
        assert!(sanitize_user("   ").is_err());
        assert!(sanitize_user("walid/../etc").is_err());
        assert!(sanitize_user("walid with space").is_err());
    }
}
