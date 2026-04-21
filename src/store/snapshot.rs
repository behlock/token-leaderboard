use crate::error::{LeaderboardError, Result};
use crate::ingest::Snapshot;
use std::fs;
use std::path::Path;

/// Atomic-ish write: serialize to a sibling tmp file, then rename.
pub fn save_snapshot(path: &Path, snapshot: &Snapshot) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| LeaderboardError::FileOp {
            path: parent.display().to_string(),
            source,
        })?;
    }
    let json = serde_json::to_vec_pretty(snapshot)?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &json).map_err(|source| LeaderboardError::FileOp {
        path: tmp.display().to_string(),
        source,
    })?;
    fs::rename(&tmp, path).map_err(|source| LeaderboardError::FileOp {
        path: path.display().to_string(),
        source,
    })?;
    Ok(())
}

pub fn load_snapshot(path: &Path) -> Result<Snapshot> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(LeaderboardError::MissingSnapshot {
                path: path.display().to_string(),
            });
        }
        Err(source) => {
            return Err(LeaderboardError::FileOp {
                path: path.display().to_string(),
                source,
            });
        }
    };
    Ok(serde_json::from_slice(&bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingest::{Session, Snapshot};
    use chrono::Utc;
    use tempfile::tempdir;

    fn sample_snapshot(user: &str) -> Snapshot {
        Snapshot {
            user: Some(user.to_string()),
            generated_at: Utc::now(),
            sessions: vec![Session {
                session_id: "s1".to_string(),
                started_at: Utc::now(),
                ended_at: Utc::now(),
                cwd_hash: Some("deadbeef".to_string()),
                primary_model: Some("claude-sonnet-4-6".to_string()),
                message_count: 3,
                input_tokens: 100,
                output_tokens: 50,
                cache_creation_tokens: 0,
            }],
        }
    }

    #[test]
    fn snapshot_roundtrips() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("sessions.json");
        save_snapshot(&path, &sample_snapshot("walid")).unwrap();
        let loaded = load_snapshot(&path).unwrap();
        assert_eq!(loaded.sessions.len(), 1);
        assert_eq!(loaded.sessions[0].input_tokens, 100);
    }

    #[test]
    fn missing_snapshot_is_typed_error() {
        let dir = tempdir().unwrap();
        assert!(matches!(
            load_snapshot(&dir.path().join("absent.json")),
            Err(LeaderboardError::MissingSnapshot { .. })
        ));
    }
}
