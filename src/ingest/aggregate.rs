use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A single Claude Code session, rolled up from many JSONL lines.
///
/// Only metrics live here — no prompt text, no file paths, no tool results.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub session_id: String,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    /// sha256(cwd)[:16] — the raw cwd never leaves the laptop.
    pub cwd_hash: Option<String>,
    /// Most-used model this session (by message count).
    pub primary_model: Option<String>,
    pub message_count: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_tokens: u64,
}

/// What `token-leaderboard ingest` writes to disk and `token-leaderboard push` publishes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub user: Option<String>,
    pub generated_at: DateTime<Utc>,
    pub sessions: Vec<Session>,
}

/// Accumulator used while streaming JSONL files.
#[derive(Debug, Default)]
pub struct SessionBuilder {
    pub session_id: String,
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub cwd_hash: Option<String>,
    pub model_counts: HashMap<String, u64>,
    pub message_count: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_tokens: u64,
}

impl SessionBuilder {
    pub fn new(session_id: String) -> Self {
        Self {
            session_id,
            ..Default::default()
        }
    }

    pub fn observe_ts(&mut self, ts: DateTime<Utc>) {
        self.started_at = Some(match self.started_at {
            Some(cur) if cur < ts => cur,
            _ => ts,
        });
        self.ended_at = Some(match self.ended_at {
            Some(cur) if cur > ts => cur,
            _ => ts,
        });
    }

    pub fn observe_cwd_hash(&mut self, hash: String) {
        if self.cwd_hash.is_none() {
            self.cwd_hash = Some(hash);
        }
    }

    pub fn observe_model(&mut self, model: &str) {
        *self.model_counts.entry(model.to_string()).or_insert(0) += 1;
    }

    pub fn build(self) -> Option<Session> {
        let started_at = self.started_at?;
        let ended_at = self.ended_at?;
        let primary_model = self
            .model_counts
            .into_iter()
            .max_by_key(|(_, count)| *count)
            .map(|(m, _)| m);
        Some(Session {
            session_id: self.session_id,
            started_at,
            ended_at,
            cwd_hash: self.cwd_hash,
            primary_model,
            message_count: self.message_count,
            input_tokens: self.input_tokens,
            output_tokens: self.output_tokens,
            cache_creation_tokens: self.cache_creation_tokens,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn observe_ts_tracks_min_and_max() {
        let mut b = SessionBuilder::new("s".to_string());
        let t1 = Utc.with_ymd_and_hms(2026, 4, 10, 9, 0, 0).unwrap();
        let t2 = Utc.with_ymd_and_hms(2026, 4, 10, 10, 0, 0).unwrap();
        let t3 = Utc.with_ymd_and_hms(2026, 4, 10, 11, 0, 0).unwrap();
        b.observe_ts(t2);
        b.observe_ts(t1);
        b.observe_ts(t3);
        assert_eq!(b.started_at, Some(t1));
        assert_eq!(b.ended_at, Some(t3));
    }

    #[test]
    fn primary_model_is_the_most_used() {
        let mut b = SessionBuilder::new("s".to_string());
        b.observe_ts(Utc::now());
        b.observe_model("claude-sonnet-4-6");
        b.observe_model("claude-sonnet-4-6");
        b.observe_model("claude-haiku-4-5");
        let s = b.build().unwrap();
        assert_eq!(s.primary_model.as_deref(), Some("claude-sonnet-4-6"));
    }
}
