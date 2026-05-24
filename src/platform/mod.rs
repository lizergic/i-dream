//! Cross-platform abstraction for file paths, autostart registration, and
//! browser launching.
//!
//! `paths` is a free-function module — it handles everything that's the same
//! across OSes (just home-dir resolution differs, which `dirs` already
//! handles). The OS-specific submodules each define a unit struct `Impl` that
//! implements the `Platform` trait. `current` is a re-export of the active
//! OS's submodule, so call sites use `current::Impl::install_autostart(&p)?`.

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
/// autostart, render the autostart artifact (for --print-only previews), and
/// open a file in the user's default browser.
pub trait Platform {
    fn install_autostart(binary_path: &Path) -> anyhow::Result<()>;
    fn uninstall_autostart() -> anyhow::Result<()>;
    fn autostart_status() -> AutostartStatus;
    /// Render the autostart artifact body — schtasks Task XML on Windows,
    /// launchd plist on macOS, systemd unit on Linux — without touching the
    /// filesystem. Used by `i-dream install --print-only`.
    fn render_autostart(binary_path: &Path) -> anyhow::Result<String>;
    fn open_in_browser(path: &Path) -> anyhow::Result<()>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum AutostartStatus {
    Registered,
    NotRegistered,
    Unknown(String),
}
