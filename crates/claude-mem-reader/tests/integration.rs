//! Phase C integration tests.
//!
//! C2 (this file) drives `ClaudeMemReader::open` + the `Transcript` impl;
//! C4 adds fallback tests; C6 adds factory tests. All three groups live
//! here so the crate has a single integration-test target.

use claude_mem_reader::types::Transcript;
use claude_mem_reader::ClaudeMemReader;
use rusqlite::Connection;
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};
use tempfile::TempDir;

fn seed_db() -> (TempDir, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("claude-mem.db");
    let conn = Connection::open(&path).unwrap();
    let sql = include_str!("fixtures/seed.sql");
    conn.execute_batch(sql).unwrap();
    drop(conn);
    (tmp, path)
}

#[test]
fn opens_existing_db_readonly() {
    let (_tmp, path) = seed_db();
    let r = ClaudeMemReader::open(&path);
    assert!(r.is_ok(), "{:?}", r.err());
}

#[test]
fn rejects_missing_db() {
    let r = ClaudeMemReader::open(std::path::Path::new(
        "M:/nonexistent-test-path/claude-mem.db",
    ));
    assert!(r.is_err());
}

#[test]
fn observations_since_returns_seeded_rows() {
    let (_tmp, path) = seed_db();
    let r = ClaudeMemReader::open(&path).unwrap();
    let obs = r.observations_since(UNIX_EPOCH).unwrap();
    assert_eq!(obs.len(), 3);
    assert_eq!(obs[0].session_id, "s-001");
    assert!(obs.iter().any(|o| o.kind == "bugfix"));
}

#[test]
fn observations_since_respects_cutoff() {
    let (_tmp, path) = seed_db();
    let r = ClaudeMemReader::open(&path).unwrap();
    // Cutoff between observation 2 (epoch 1745147400) and 3 (epoch 1745148300).
    let cutoff = UNIX_EPOCH + Duration::from_secs(1745148000);
    let obs = r.observations_since(cutoff).unwrap();
    assert_eq!(obs.len(), 1);
    assert_eq!(obs[0].kind, "discovery");
}

#[test]
fn sessions_in_range_returns_seeded_session() {
    let (_tmp, path) = seed_db();
    let r = ClaudeMemReader::open(&path).unwrap();
    let sess = r
        .sessions_in_range(UNIX_EPOCH, UNIX_EPOCH + Duration::from_secs(2_000_000_000))
        .unwrap();
    assert_eq!(sess.len(), 1);
    assert_eq!(sess[0].id, "s-001");
}

#[test]
fn summaries_for_session_returns_seeded_summary() {
    let (_tmp, path) = seed_db();
    let r = ClaudeMemReader::open(&path).unwrap();
    let s = r.summaries_for_session("s-001").unwrap();
    assert_eq!(s.len(), 1);
    assert!(s[0].content.contains("fix flaky test"));
}

#[test]
fn concurrent_read_while_wal_writer_active() {
    // Simulates claude-mem's Bun worker holding a writer — i-dream must
    // still be able to read without blocking.
    let (_tmp, path) = seed_db();
    let writer = Connection::open(&path).unwrap();
    writer.execute_batch("PRAGMA journal_mode = WAL").unwrap();
    writer
        .execute(
            "INSERT INTO observations \
                (memory_session_id, project, text, type, created_at, created_at_epoch) \
             VALUES (?, ?, ?, ?, ?, ?)",
            rusqlite::params![
                "s-001",
                "/work/foo",
                "new obs",
                "feature",
                "2026-04-20T12:00:00Z",
                1745150000i64
            ],
        )
        .unwrap();
    // Writer still open — reader opens in parallel.
    let r = ClaudeMemReader::open(&path).unwrap();
    let obs = r.observations_since(UNIX_EPOCH).unwrap();
    assert!(obs.len() >= 3, "read failed under concurrent write");
}
