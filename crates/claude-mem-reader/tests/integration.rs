//! Phase C integration tests.
//!
//! C2 (this file) drives `ClaudeMemReader::open` + the `Transcript` impl;
//! C4 adds fallback tests; C6 adds factory tests. All three groups live
//! here so the crate has a single integration-test target.

use claude_mem_reader::types::Transcript;
use claude_mem_reader::{ClaudeMemReader, TranscriptFileReader};
use rusqlite::Connection;
use std::fs;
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
fn fallback_reader_scans_transcript_jsonl() {
    let tmp = TempDir::new().unwrap();
    let projects_dir = tmp.path().join(".claude/projects/myproject");
    fs::create_dir_all(&projects_dir).unwrap();
    let transcript = projects_dir.join("transcript.jsonl");
    let lines = [
        r#"{"type":"tool_use","name":"Bash","timestamp":"2026-04-20T10:15:00Z","session_id":"s-fb-1"}"#,
        r#"{"type":"tool_use","name":"Read","timestamp":"2026-04-20T10:16:00Z","session_id":"s-fb-1"}"#,
    ]
    .join("\n");
    fs::write(&transcript, lines).unwrap();

    let r = TranscriptFileReader::new(&tmp.path().join(".claude/projects"));
    let obs = r.observations_since(UNIX_EPOCH).unwrap();
    assert_eq!(obs.len(), 2);
    assert_eq!(obs[0].session_id, "s-fb-1");
    assert!(obs.iter().any(|o| o.text == "Bash"));
    assert!(obs.iter().any(|o| o.text == "Read"));
}

#[test]
fn fallback_reader_returns_empty_for_missing_dir() {
    let tmp = TempDir::new().unwrap();
    let r = TranscriptFileReader::new(&tmp.path().join("does-not-exist"));
    let obs = r.observations_since(UNIX_EPOCH).unwrap();
    assert!(obs.is_empty());
}

#[test]
fn list_session_files_walks_projects_subdirs() {
    // Phase D contract: TranscriptFileReader exposes the file-discovery
    // primitive previously hand-rolled in i-dream's transcript module.
    let tmp = TempDir::new().unwrap();
    let projects = tmp.path().join("projects");
    let p1 = projects.join("-Users-foo");
    let p2 = projects.join("-Users-bar");
    fs::create_dir_all(&p1).unwrap();
    fs::create_dir_all(&p2).unwrap();
    fs::write(p1.join("session-1.jsonl"), "").unwrap();
    fs::write(p1.join("session-2.jsonl"), "").unwrap();
    fs::write(p1.join("notes.md"), "ignored").unwrap();
    fs::write(p2.join("session-3.jsonl"), "").unwrap();

    let r = TranscriptFileReader::new(&projects);
    let files = r.list_session_files().unwrap();
    assert_eq!(files.len(), 3);
    let ids: Vec<&str> = files.iter().map(|f| f.session_id.as_str()).collect();
    assert!(ids.contains(&"session-1"));
    assert!(ids.contains(&"session-2"));
    assert!(ids.contains(&"session-3"));
    // Ordering is stable so repeated scans produce deterministic output.
    let mut sorted = files.clone();
    sorted.sort_by(|a, b| a.path.cmp(&b.path));
    assert_eq!(
        sorted.iter().map(|f| &f.path).collect::<Vec<_>>(),
        files.iter().map(|f| &f.path).collect::<Vec<_>>(),
    );
}

#[test]
fn list_session_files_returns_empty_for_missing_dir() {
    let tmp = TempDir::new().unwrap();
    let r = TranscriptFileReader::new(&tmp.path().join("never-created"));
    let files = r.list_session_files().unwrap();
    assert!(files.is_empty());
}

#[test]
fn read_session_file_returns_raw_content() {
    let tmp = TempDir::new().unwrap();
    let project = tmp.path().join("projects/p1");
    fs::create_dir_all(&project).unwrap();
    let path = project.join("sess.jsonl");
    let body = "line one\nline two\n";
    fs::write(&path, body).unwrap();

    let r = TranscriptFileReader::new(&tmp.path().join("projects"));
    let content = r.read_session_file(&path).unwrap();
    assert_eq!(content, body);
}

#[test]
fn fallback_reader_skips_malformed_jsonl_lines() {
    let tmp = TempDir::new().unwrap();
    let projects_dir = tmp.path().join("p1");
    fs::create_dir_all(&projects_dir).unwrap();
    fs::write(
        projects_dir.join("transcript.jsonl"),
        // Two valid tool_use lines bracketing one garbage line and one
        // valid-but-not-tool_use line — only the bookends count.
        format!(
            "{}\n{}\n{}\n{}\n",
            r#"{"type":"tool_use","name":"Grep","timestamp":"2026-04-20T10:15:00Z","session_id":"s-1"}"#,
            "{this isn't json",
            r#"{"type":"chat","content":"hi","session_id":"s-1"}"#,
            r#"{"type":"tool_use","name":"Edit","timestamp":"2026-04-20T10:17:00Z","session_id":"s-1"}"#,
        ),
    )
    .unwrap();

    let r = TranscriptFileReader::new(tmp.path());
    let obs = r.observations_since(UNIX_EPOCH).unwrap();
    assert_eq!(obs.len(), 2);
}

#[test]
fn factory_prefers_db_when_present() {
    let (_tmp, db_path) = seed_db();
    let projects_dir = std::path::Path::new("M:/nonexistent-test-projects");
    let t = claude_mem_reader::open_best_effort(&db_path, projects_dir);
    let obs = t.observations_since(UNIX_EPOCH).unwrap();
    assert_eq!(obs.len(), 3);
}

#[test]
fn factory_falls_back_when_db_absent() {
    let tmp = TempDir::new().unwrap();
    let projects_dir = tmp.path().join(".claude/projects/p1");
    fs::create_dir_all(&projects_dir).unwrap();
    fs::write(
        projects_dir.join("transcript.jsonl"),
        r#"{"type":"tool_use","name":"Bash","timestamp":"2026-04-20T10:15:00Z","session_id":"s-fb-1"}"#,
    )
    .unwrap();
    let t = claude_mem_reader::open_best_effort(
        &tmp.path().join("nonexistent.db"),
        &tmp.path().join(".claude/projects"),
    );
    let obs = t.observations_since(UNIX_EPOCH).unwrap();
    assert_eq!(obs.len(), 1);
    assert_eq!(obs[0].session_id, "s-fb-1");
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
