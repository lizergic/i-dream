//! Cross-platform touch-file signal mailbox.
//!
//! The hook scripts and the daemon do not share a Unix socket on Windows;
//! they exchange events through small JSON files in a designated signal
//! directory. The writer creates each file via tempfile + rename so a
//! reader never observes a partial payload, and the reader drains files
//! atomically so a slow daemon doesn't see the same event twice.

mod reader;
mod writer;

pub use reader::{ReceivedSignal, SignalReader};
pub use writer::SignalWriter;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalEvent {
    SessionStart,
    UserPromptSubmit,
    PostToolUse,
    Stop,
    SessionEnd,
}

impl SignalEvent {
    pub fn as_filename_prefix(&self) -> &'static str {
        match self {
            SignalEvent::SessionStart => "session_start",
            SignalEvent::UserPromptSubmit => "user_prompt_submit",
            SignalEvent::PostToolUse => "post_tool_use",
            SignalEvent::Stop => "stop",
            SignalEvent::SessionEnd => "session_end",
        }
    }

    pub fn from_filename_prefix(s: &str) -> Option<Self> {
        match s {
            "session_start" => Some(SignalEvent::SessionStart),
            "user_prompt_submit" => Some(SignalEvent::UserPromptSubmit),
            "post_tool_use" => Some(SignalEvent::PostToolUse),
            "stop" => Some(SignalEvent::Stop),
            "session_end" => Some(SignalEvent::SessionEnd),
            _ => None,
        }
    }
}
