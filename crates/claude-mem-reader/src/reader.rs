use crate::types::{Observation, Session, Summary, Transcript};
use crate::ReaderError;
use anyhow::Context;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct ClaudeMemReader {
    conn: Connection,
}

impl ClaudeMemReader {
    pub fn open(path: &Path) -> Result<Self, ReaderError> {
        if !path.exists() {
            return Err(ReaderError::NotFound(path.display().to_string()));
        }
        // Read-only flag prevents accidental writes and lets us share
        // the file with claude-mem's writer over WAL without contention.
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY;
        let conn = Connection::open_with_flags(path, flags)?;
        Ok(Self { conn })
    }
}

impl Transcript for ClaudeMemReader {
    fn observations_since(&self, ts: SystemTime) -> anyhow::Result<Vec<Observation>> {
        let cutoff = ts.duration_since(UNIX_EPOCH)?.as_secs() as i64;
        // The view doesn't expose `created_at_epoch`, so we join back
        // to the underlying table for the cutoff filter. A follow-up
        // PR could add the epoch column to `v_observations` and let
        // us drop the join.
        let mut stmt = self.conn.prepare(
            "SELECT o.id, o.memory_session_id, v.kind, v.text, v.created_at, v.tool_name \
               FROM v_observations v \
               JOIN observations o ON o.id = v.id \
              WHERE o.created_at_epoch >= ?1 \
              ORDER BY o.created_at_epoch ASC",
        )?;
        let rows = stmt.query_map([cutoff], |row| {
            Ok(Observation {
                id: row.get(0)?,
                session_id: row.get(1)?,
                kind: row.get(2)?,
                text: row.get::<_, Option<String>>(3)?.unwrap_or_default(),
                created_at: row.get(4)?,
                tool_name: row.get(5)?,
            })
        })?;
        rows.collect::<Result<_, _>>().context("query observations")
    }

    fn sessions_in_range(
        &self,
        _start: SystemTime,
        _end: SystemTime,
    ) -> anyhow::Result<Vec<Session>> {
        // The view exposes started_at as ISO-8601 text, not epoch — a
        // proper range filter wants either an indexed epoch column or
        // string-comparison on ISO timestamps. Returning all sessions
        // and letting the caller filter is fine for now; a follow-up
        // PR should add an epoch column to v_sessions.
        let mut stmt = self
            .conn
            .prepare("SELECT id, started_at, ended_at, cwd, model FROM v_sessions")?;
        let rows = stmt.query_map([], |row| {
            Ok(Session {
                id: row.get(0)?,
                started_at: row.get(1)?,
                ended_at: row.get(2)?,
                cwd: row.get(3)?,
                model: row.get(4)?,
            })
        })?;
        rows.collect::<Result<_, _>>().context("query sessions")
    }

    fn summaries_for_session(&self, id: &str) -> anyhow::Result<Vec<Summary>> {
        let mut stmt = self.conn.prepare(
            "SELECT session_id, content, created_at FROM v_summaries WHERE session_id = ?1",
        )?;
        let rows = stmt.query_map([id], |row| {
            Ok(Summary {
                session_id: row.get(0)?,
                content: row.get(1)?,
                created_at: row.get(2)?,
            })
        })?;
        rows.collect::<Result<_, _>>().context("query summaries")
    }
}
