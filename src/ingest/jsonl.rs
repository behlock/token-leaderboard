use super::aggregate::{Session, SessionBuilder};
use crate::error::{LeaderboardError, Result};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;
use tracing::{debug, warn};
use walkdir::WalkDir;

/// Parse every `*.jsonl` under `projects_dir`, aggregate by `sessionId`, and
/// return one `Session` per distinct id.
pub fn ingest_dir(projects_dir: &Path) -> Result<Vec<Session>> {
    if !projects_dir.exists() {
        return Err(LeaderboardError::MissingProjectsDir {
            path: projects_dir.display().to_string(),
        });
    }

    let mut builders: HashMap<String, SessionBuilder> = HashMap::new();

    for entry in WalkDir::new(projects_dir)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if !entry.file_type().is_file() {
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        debug!("ingesting {}", path.display());
        if let Err(e) = ingest_file(path, &mut builders) {
            warn!("skipping {}: {}", path.display(), e);
        }
    }

    Ok(builders.into_values().filter_map(|b| b.build()).collect())
}

fn ingest_file(path: &Path, builders: &mut HashMap<String, SessionBuilder>) -> Result<()> {
    let file = File::open(path).map_err(|source| LeaderboardError::FileOp {
        path: path.display().to_string(),
        source,
    })?;
    let reader = BufReader::new(file);

    for (lineno, line) in reader.lines().enumerate() {
        let line = match line {
            Ok(l) if !l.trim().is_empty() => l,
            Ok(_) => continue,
            Err(e) => {
                warn!("{}:{} read error: {}", path.display(), lineno + 1, e);
                continue;
            }
        };

        let event: RawEvent = match serde_json::from_str(&line) {
            Ok(e) => e,
            Err(e) => {
                warn!("{}:{} parse error: {}", path.display(), lineno + 1, e);
                continue;
            }
        };

        // Drop sidechain (sub-agent) lines — they'd double-count tokens.
        // See ccusage issue #913.
        if event.is_sidechain.unwrap_or(false) {
            continue;
        }

        let Some(session_id) = event.session_id else {
            continue;
        };

        let builder = builders
            .entry(session_id.clone())
            .or_insert_with(|| SessionBuilder::new(session_id.clone()));

        if let Some(ts) = event.timestamp {
            builder.observe_ts(ts);
        }

        if let Some(cwd) = event.cwd.as_deref() {
            builder.observe_cwd_hash(hash_cwd(cwd));
        }

        // Only assistant messages carry usage data.
        if event.kind.as_deref() == Some("assistant") {
            builder.message_count += 1;
            if let Some(message) = event.message.as_ref() {
                if let Some(model) = message.model.as_deref() {
                    builder.observe_model(model);
                }
                if let Some(usage) = message.usage.as_ref() {
                    builder.input_tokens += usage.input_tokens.unwrap_or(0);
                    builder.output_tokens += usage.output_tokens.unwrap_or(0);
                    builder.cache_creation_tokens += usage.cache_creation_input_tokens.unwrap_or(0);
                }
            }
        }
    }

    Ok(())
}

fn hash_cwd(cwd: &str) -> String {
    let mut h = Sha256::new();
    h.update(cwd.as_bytes());
    let full = hex::encode(h.finalize());
    full[..16].to_string()
}

// ---- raw JSONL shapes ----
// Claude Code writes many event types to the same file; we pick out the fields
// we care about and leave the rest alone. All fields are optional because the
// schema is not a stable public contract.

#[derive(Debug, Deserialize)]
struct RawEvent {
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(rename = "sessionId")]
    session_id: Option<String>,
    timestamp: Option<DateTime<Utc>>,
    cwd: Option<String>,
    #[serde(rename = "isSidechain")]
    is_sidechain: Option<bool>,
    message: Option<RawMessage>,
}

#[derive(Debug, Deserialize)]
struct RawMessage {
    model: Option<String>,
    usage: Option<RawUsage>,
}

#[derive(Debug, Deserialize)]
struct RawUsage {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    fn write_jsonl(path: &Path, lines: &[&str]) {
        let mut f = File::create(path).unwrap();
        for l in lines {
            writeln!(f, "{}", l).unwrap();
        }
    }

    #[test]
    fn aggregates_assistant_usage_across_lines() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("a.jsonl");
        write_jsonl(
            &path,
            &[
                r#"{"type":"user","sessionId":"s1","timestamp":"2026-04-10T09:00:00Z","cwd":"/Users/walid/foo"}"#,
                r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-04-10T09:00:05Z","message":{"model":"claude-sonnet-4-6","usage":{"input_tokens":100,"output_tokens":50,"cache_read_input_tokens":200}}}"#,
                r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-04-10T09:01:00Z","message":{"model":"claude-sonnet-4-6","usage":{"input_tokens":10,"output_tokens":5}}}"#,
            ],
        );
        let sessions = ingest_dir(dir.path()).unwrap();
        assert_eq!(sessions.len(), 1);
        let s = &sessions[0];
        assert_eq!(s.session_id, "s1");
        assert_eq!(s.message_count, 2);
        assert_eq!(s.input_tokens, 110);
        assert_eq!(s.output_tokens, 55);
        assert_eq!(s.primary_model.as_deref(), Some("claude-sonnet-4-6"));
        assert!(s.cwd_hash.is_some());
    }

    #[test]
    fn sidechain_lines_are_ignored() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("a.jsonl");
        write_jsonl(
            &path,
            &[
                r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-04-10T09:00:00Z","message":{"model":"x","usage":{"input_tokens":1,"output_tokens":1}}}"#,
                r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-04-10T09:00:01Z","isSidechain":true,"message":{"model":"x","usage":{"input_tokens":999,"output_tokens":999}}}"#,
            ],
        );
        let sessions = ingest_dir(dir.path()).unwrap();
        let s = &sessions[0];
        assert_eq!(s.input_tokens, 1);
        assert_eq!(s.output_tokens, 1);
        assert_eq!(s.message_count, 1);
    }

    #[test]
    fn missing_dir_is_typed_error() {
        let err = ingest_dir(Path::new("/does/not/exist")).unwrap_err();
        assert!(matches!(err, LeaderboardError::MissingProjectsDir { .. }));
    }

    #[test]
    fn invalid_lines_are_skipped_not_fatal() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("a.jsonl");
        write_jsonl(
            &path,
            &[
                "not json",
                r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-04-10T09:00:00Z","message":{"model":"x","usage":{"input_tokens":7,"output_tokens":3}}}"#,
            ],
        );
        let sessions = ingest_dir(dir.path()).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].input_tokens, 7);
    }
}
