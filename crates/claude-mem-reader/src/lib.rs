//! Read-only adapter for `claude-mem.db` and the transcript-file fallback.
//!
//! Phase C of the i-dream × claude-mem federation. Two readers behind a
//! shared `Transcript` trait:
//!
//! - [`ClaudeMemReader`] — opens `~/.claude-mem/claude-mem.db` in
//!   `mode=ro` and queries the federation views (`v_observations`,
//!   `v_sessions`, `v_summaries`) created by claude-mem migration 28.
//! - [`TranscriptFileReader`] — scans `~/.claude/projects/*/transcript.jsonl`
//!   for environments where claude-mem isn't installed yet.
//!
//! Use [`open_best_effort`] to pick whichever is available without
//! callers having to branch.

pub mod types;

mod fallback;
mod reader;

pub use fallback::TranscriptFileReader;
pub use reader::ClaudeMemReader;
pub use types::*;

use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ReaderError {
    #[error("database not found: {0}")]
    NotFound(String),
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid data: {0}")]
    Invalid(String),
}

pub fn is_present(db_path: &Path) -> bool {
    db_path.exists()
}
