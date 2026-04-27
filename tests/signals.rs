//! Phase B Task B1: failing tests for the touch-file signal layer.
//!
//! Drives `i_dream::signals::{SignalEvent, SignalWriter, SignalReader}`.
//! Compile-fails until Task B2 lands the implementation.

use i_dream::signals::{SignalEvent, SignalReader, SignalWriter};
use std::fs;
use tempfile::TempDir;

#[test]
fn writer_creates_file_in_signal_dir() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().to_path_buf();
    fs::create_dir_all(&dir).unwrap();
    let w = SignalWriter::new(dir.clone());
    w.write(SignalEvent::SessionStart, b"{\"session_id\":\"abc\"}")
        .unwrap();
    let entries: Vec<_> = fs::read_dir(&dir).unwrap().filter_map(Result::ok).collect();
    assert_eq!(entries.len(), 1);
    let name = entries[0].file_name().into_string().unwrap();
    assert!(name.starts_with("session_start."), "got: {name}");
    assert!(name.ends_with(".json"));
}

#[test]
fn reader_returns_and_removes_signals() {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path().to_path_buf();
    fs::create_dir_all(&dir).unwrap();
    let w = SignalWriter::new(dir.clone());
    w.write(SignalEvent::Stop, b"{}").unwrap();
    w.write(SignalEvent::PostToolUse, b"{}").unwrap();

    let r = SignalReader::new(dir.clone());
    let sigs = r.drain().unwrap();
    assert_eq!(sigs.len(), 2);

    let remaining: Vec<_> = fs::read_dir(&dir).unwrap().filter_map(Result::ok).collect();
    assert_eq!(remaining.len(), 0);
}

#[test]
fn reader_handles_empty_dir() {
    let tmp = TempDir::new().unwrap();
    let r = SignalReader::new(tmp.path().to_path_buf());
    assert_eq!(r.drain().unwrap().len(), 0);
}

#[test]
fn reader_skips_malformed_json_but_deletes_them() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("session_start.1234.5678.json"), "{not json").unwrap();
    let r = SignalReader::new(tmp.path().to_path_buf());
    let sigs = r.drain().unwrap();
    assert_eq!(sigs.len(), 0);
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
}
