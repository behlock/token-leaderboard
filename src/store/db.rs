use crate::error::{LeaderboardError, Result};
use crate::ingest::Session;
use crate::report::TeamRow;
use chrono::{DateTime, Utc};
use libsql::{params, Builder, Connection, Database};

const SCHEMA: &str = "\
CREATE TABLE IF NOT EXISTS sessions (
    user                    TEXT NOT NULL,
    session_id              TEXT NOT NULL,
    started_at              TEXT NOT NULL,
    ended_at                TEXT NOT NULL,
    cwd_hash                TEXT,
    primary_model           TEXT,
    message_count           INTEGER NOT NULL,
    input_tokens            INTEGER NOT NULL,
    output_tokens           INTEGER NOT NULL,
    cache_creation_tokens   INTEGER NOT NULL,
    updated_at              TEXT NOT NULL,
    PRIMARY KEY (user, session_id)
);
";

/// Thin wrapper so callers don't have to know the libsql type.
pub struct Db {
    _db: Database,
    pub conn: Connection,
}

/// Open a remote libSQL connection.
pub async fn connect(url: &str, token: &str) -> Result<Db> {
    let db = Builder::new_remote(url.to_string(), token.to_string())
        .build()
        .await
        .map_err(db_err)?;
    let conn = db.connect().map_err(db_err)?;
    Ok(Db { _db: db, conn })
}

/// Apply the schema. Idempotent.
pub async fn migrate(db: &Db) -> Result<()> {
    db.conn.execute_batch(SCHEMA).await.map_err(db_err)?;
    // Drop the retired column on existing DBs; ignore "no such column" on fresh ones.
    let _ = db
        .conn
        .execute("ALTER TABLE sessions DROP COLUMN cache_read_tokens", ())
        .await;
    Ok(())
}

/// Upsert every session under `user`. Returns the number of rows written.
pub async fn upsert_sessions(db: &Db, user: &str, sessions: &[Session]) -> Result<usize> {
    let now = Utc::now().to_rfc3339();
    let mut count = 0;
    for s in sessions {
        db.conn
            .execute(
                "INSERT OR REPLACE INTO sessions \
                 (user, session_id, started_at, ended_at, cwd_hash, primary_model, \
                  message_count, input_tokens, output_tokens, \
                  cache_creation_tokens, updated_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![
                    user,
                    s.session_id.clone(),
                    s.started_at.to_rfc3339(),
                    s.ended_at.to_rfc3339(),
                    s.cwd_hash.clone(),
                    s.primary_model.clone(),
                    s.message_count as i64,
                    s.input_tokens as i64,
                    s.output_tokens as i64,
                    s.cache_creation_tokens as i64,
                    now.clone(),
                ],
            )
            .await
            .map_err(db_err)?;
        count += 1;
    }
    Ok(count)
}

/// One row per teammate, aggregated via SQL.
pub async fn list_team(db: &Db) -> Result<Vec<TeamRow>> {
    let mut rows = db
        .conn
        .query(
            "SELECT user, \
                    COUNT(*)                        AS sessions, \
                    COALESCE(SUM(message_count),0)  AS messages, \
                    COALESCE(SUM(input_tokens),0), \
                    COALESCE(SUM(output_tokens),0), \
                    COALESCE(SUM(cache_creation_tokens),0), \
                    MAX(updated_at)                 AS last_push \
             FROM sessions \
             GROUP BY user \
             ORDER BY SUM(output_tokens) DESC, user ASC",
            (),
        )
        .await
        .map_err(db_err)?;

    let mut out = Vec::new();
    while let Some(row) = rows.next().await.map_err(db_err)? {
        let last_push_str: String = row.get(6).map_err(db_err)?;
        let generated_at: DateTime<Utc> = DateTime::parse_from_rfc3339(&last_push_str)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        out.push(TeamRow {
            user: row.get::<String>(0).map_err(db_err)?,
            generated_at,
            sessions: row.get::<i64>(1).map_err(db_err)? as u64,
            messages: row.get::<i64>(2).map_err(db_err)? as u64,
            input_tokens: row.get::<i64>(3).map_err(db_err)? as u64,
            output_tokens: row.get::<i64>(4).map_err(db_err)? as u64,
            cache_creation_tokens: row.get::<i64>(5).map_err(db_err)? as u64,
        });
    }
    Ok(out)
}

fn db_err(e: impl std::fmt::Display) -> LeaderboardError {
    LeaderboardError::Database(e.to_string())
}
