//! Linux autostart via `systemd --user` unit.
//!
//! Unit lives at `~/.config/systemd/user/i-dream.service`. After install we
//! `daemon-reload` and `enable --now`. Linux is best-effort per spec D2 — no
//! crontab fallback in v1; user is expected to have systemd available
//! (true on virtually every modern desktop distro).

use super::{AutostartStatus, Platform, paths};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const UNIT_NAME: &str = "i-dream.service";

fn unit_path() -> PathBuf {
    paths::home_dir()
        .join(".config/systemd/user")
        .join(UNIT_NAME)
}

pub fn build_systemd_unit(binary: &Path) -> String {
    format!(
        r#"[Unit]
Description=i-dream daemon (subconscious for Claude Code)

[Service]
Type=simple
ExecStart={} start
Restart=on-failure
RestartSec=60
StandardOutput=append:{}
StandardError=append:{}

[Install]
WantedBy=default.target
"#,
        binary.display(),
        paths::logs_dir().join("systemd.out.log").display(),
        paths::logs_dir().join("systemd.err.log").display(),
    )
}

pub struct Impl;

impl Platform for Impl {
    fn install_autostart(binary_path: &Path) -> anyhow::Result<()> {
        let p = unit_path();
        fs::create_dir_all(p.parent().unwrap())?;
        fs::write(&p, build_systemd_unit(binary_path))?;
        let _ = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .status()?;
        let _ = Command::new("systemctl")
            .args(["--user", "enable", "--now", UNIT_NAME])
            .status()?;
        Ok(())
    }

    fn uninstall_autostart() -> anyhow::Result<()> {
        let p = unit_path();
        if p.exists() {
            let _ = Command::new("systemctl")
                .args(["--user", "disable", "--now", UNIT_NAME])
                .status();
            fs::remove_file(&p)?;
            let _ = Command::new("systemctl")
                .args(["--user", "daemon-reload"])
                .status();
        }
        Ok(())
    }

    fn render_autostart(binary_path: &Path) -> anyhow::Result<String> {
        Ok(build_systemd_unit(binary_path))
    }

    fn autostart_status() -> AutostartStatus {
        if unit_path().exists() {
            AutostartStatus::Registered
        } else {
            AutostartStatus::NotRegistered
        }
    }

    fn open_in_browser(path: &Path) -> anyhow::Result<()> {
        Command::new("xdg-open").arg(path).status()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::build_systemd_unit;
    use std::path::PathBuf;

    #[test]
    fn unit_contains_exec_path() {
        let unit = build_systemd_unit(&PathBuf::from("/home/u/.cargo/bin/i-dream"));
        assert!(unit.contains("/home/u/.cargo/bin/i-dream"));
        assert!(unit.contains("ExecStart"));
        assert!(unit.contains("Restart=on-failure"));
    }
}
