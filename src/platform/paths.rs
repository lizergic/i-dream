//! Single source of truth for every path the daemon and CLI touch.
//!
//! All paths anchor on `home_dir()`, which `dirs::home_dir()` already
//! resolves correctly across HOME (Unix) and USERPROFILE (Windows). Tests
//! sandbox by overriding both env vars when running on either OS.

use std::path::PathBuf;

pub fn home_dir() -> PathBuf {
    dirs::home_dir().expect("HOME/USERPROFILE must be set")
}

pub fn subconscious_dir() -> PathBuf {
    home_dir().join(".claude").join("subconscious")
}

pub fn signal_dir() -> PathBuf {
    subconscious_dir().join("signals")
}

pub fn dreams_dir() -> PathBuf {
    subconscious_dir().join("dreams")
}

pub fn metacog_dir() -> PathBuf {
    subconscious_dir().join("metacog")
}

pub fn valence_dir() -> PathBuf {
    subconscious_dir().join("valence")
}

pub fn introspection_dir() -> PathBuf {
    subconscious_dir().join("introspection")
}

pub fn intentions_dir() -> PathBuf {
    subconscious_dir().join("intentions")
}

pub fn logs_dir() -> PathBuf {
    subconscious_dir().join("logs")
}

pub fn state_json() -> PathBuf {
    subconscious_dir().join("state.json")
}

pub fn digest_json() -> PathBuf {
    subconscious_dir().join("digest.json")
}

pub fn report_html() -> PathBuf {
    subconscious_dir().join("report.html")
}

pub fn claude_mem_db() -> PathBuf {
    home_dir().join(".claude-mem").join("claude-mem.db")
}

pub fn config_toml() -> PathBuf {
    subconscious_dir().join("config.toml")
}
