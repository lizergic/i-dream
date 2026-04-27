//! Cross-platform abstraction for file paths, autostart registration, and
//! browser launching.
//!
//! `paths` is a free-function module — it handles everything that's the same
//! across OSes (just home-dir resolution differs, which `dirs` already
//! handles). The OS-specific submodules each define a unit struct `Impl` that
//! implements the `Platform` trait. `current` is a re-export of the active
//! OS's submodule, so call sites use `current::Impl::install_autostart(&p)?`.
//!
//! See M:/Github/i-dream-windows/docs/specs/2026-04-22-claude-mem-idream-federation-design.md §6.2

pub mod paths;

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "macos")]
pub use macos as current;

#[cfg(target_os = "windows")]
pub mod windows;
#[cfg(target_os = "windows")]
pub use windows as current;

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "linux")]
pub use linux as current;

use std::path::Path;

/// Each platform exposes the same operations: register/unregister/inspect
/// autostart, and open a file in the user's default browser.
pub trait Platform {
    fn install_autostart(binary_path: &Path) -> anyhow::Result<()>;
    fn uninstall_autostart() -> anyhow::Result<()>;
    fn autostart_status() -> AutostartStatus;
    fn open_in_browser(path: &Path) -> anyhow::Result<()>;

    /// Render the would-be autostart artifact (plist / Task XML / unit
    /// file body) without registering anything. Used by
    /// `i-dream install --print-only` for CI smoke tests and for users
    /// who want to inspect what the installer would do.
    fn render_autostart(binary_path: &Path) -> anyhow::Result<String>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum AutostartStatus {
    Registered,
    NotRegistered,
    Unknown(String),
}
