use chrono::{DateTime, Utc};

/// Per-teammate aggregate row. Populated by `store::db::list_team`, which runs
/// a single `GROUP BY user` query against the shared libSQL database.
#[derive(Debug, Clone)]
pub struct TeamRow {
    pub user: String,
    /// Most recent `updated_at` seen for this user — i.e. when they last pushed.
    pub generated_at: DateTime<Utc>,
    pub sessions: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_tokens: u64,
    pub messages: u64,
}

impl TeamRow {
    pub fn total_input_tokens(&self) -> u64 {
        self.input_tokens + self.cache_creation_tokens
    }

    pub fn total_tokens(&self) -> u64 {
        self.total_input_tokens() + self.output_tokens
    }
}

/// Compact fixed-width table. Aim: scannable, boring, honest.
/// Rows arrive ranked by `output_tokens` DESC from the DB.
pub fn render_stdout(rows: &[TeamRow]) -> String {
    if rows.is_empty() {
        return "No rows yet. Run `token-leaderboard sync` on a teammate's laptop.\n".to_string();
    }

    let mut out = String::new();
    out.push_str(&format!(
        "{:>4} {:<16} {:>12} {:>12} {:>10} {:>10}\n",
        "#", "user", "output_tok", "input_tok", "sessions", "messages"
    ));
    out.push_str(&"-".repeat(4 + 1 + 16 + 1 + 12 + 1 + 12 + 1 + 10 + 1 + 10));
    out.push('\n');
    for (i, r) in rows.iter().enumerate() {
        out.push_str(&format!(
            "{:>4} {:<16} {:>12} {:>12} {:>10} {:>10}\n",
            i + 1,
            truncate(&r.user, 16),
            r.output_tokens,
            r.input_tokens,
            r.sessions,
            r.messages,
        ));
    }
    out
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max.saturating_sub(1)).collect::<String>() + "…"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_handles_empty_input() {
        let out = render_stdout(&[]);
        assert!(out.contains("No rows yet"));
    }

    #[test]
    fn render_formats_rows() {
        let rows = vec![
            TeamRow {
                user: "alice".to_string(),
                generated_at: Utc::now(),
                sessions: 1,
                messages: 2,
                input_tokens: 100,
                output_tokens: 40,
                cache_creation_tokens: 0,
            },
            TeamRow {
                user: "walid".to_string(),
                generated_at: Utc::now(),
                sessions: 4,
                messages: 9,
                input_tokens: 1_000,
                output_tokens: 400,
                cache_creation_tokens: 0,
            },
        ];
        let out = render_stdout(&rows);
        assert!(out.contains("alice"));
        assert!(out.contains("walid"));
        assert!(out.contains("sessions"));
    }
}
