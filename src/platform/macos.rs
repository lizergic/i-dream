//! macOS autostart via `launchctl bootstrap` (modern) with `launchctl load`
//! fallback for older macOS. Plist lives under `~/Library/LaunchAgents/`.
//!
//! This is the same launchd-based approach the upstream service.rs uses;
//! Phase 2 wraps it behind the Platform trait so a later phase can route via
//! OS without each call site branching.

use super::{AutostartStatus, Platform, paths};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const LABEL: &str = "com.i-dream.daemon";

fn plist_path() -> PathBuf {
    paths::home_dir()
        .join("Library/LaunchAgents")
        .join(format!("{LABEL}.plist"))
}

pub fn build_plist(binary: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>           <string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{}</string>
    <string>start</string>
  </array>
  <key>RunAtLoad</key>       <true/>
  <key>KeepAlive</key>       <true/>
  <key>StandardOutPath</key> <string>{}</string>
  <key>StandardErrorPath</key><string>{}</string>
</dict>
</plist>
"#,
        binary.display(),
        paths::logs_dir().join("launchd.out.log").display(),
        paths::logs_dir().join("launchd.err.log").display(),
    )
}

pub struct Impl;

impl Platform for Impl {
    fn install_autostart(binary_path: &Path) -> anyhow::Result<()> {
        let p = plist_path();
        fs::create_dir_all(p.parent().unwrap())?;
        fs::write(&p, build_plist(binary_path))?;

        let uid = users_get_uid()?;
        let status = Command::new("launchctl")
            .args(["bootstrap", &format!("gui/{uid}"), p.to_str().unwrap()])
            .status()?;
        if !status.success() {
            // Older macOS: fall back to legacy `launchctl load`.
            let _ = Command::new("launchctl")
                .args(["load", p.to_str().unwrap()])
                .status()?;
        }
        Ok(())
    }

    fn uninstall_autostart() -> anyhow::Result<()> {
        let p = plist_path();
        if p.exists() {
            let uid = users_get_uid()?;
            let _ = Command::new("launchctl")
                .args(["bootout", &format!("gui/{uid}"), p.to_str().unwrap()])
                .status();
            fs::remove_file(&p)?;
        }
        Ok(())
    }

    fn render_autostart(binary_path: &Path) -> anyhow::Result<String> {
        Ok(build_plist(binary_path))
    }

    fn autostart_status() -> AutostartStatus {
        if plist_path().exists() {
            AutostartStatus::Registered
        } else {
            AutostartStatus::NotRegistered
        }
    }

    fn open_in_browser(path: &Path) -> anyhow::Result<()> {
        Command::new("open").arg(path).status()?;
        Ok(())
    }
}

fn users_get_uid() -> anyhow::Result<u32> {
    let out = Command::new("id").arg("-u").output()?;
    let s = String::from_utf8(out.stdout)?;
    Ok(s.trim().parse()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn plist_contains_binary_path() {
        let path = PathBuf::from("/usr/local/bin/i-dream");
        let plist = build_plist(&path);
        assert!(plist.contains("/usr/local/bin/i-dream"));
        assert!(plist.contains("com.i-dream.daemon"));
        assert!(plist.contains("<key>RunAtLoad</key>"));
        assert!(plist.contains("<true/>"));
        assert!(plist.contains("<key>KeepAlive</key>"));
    }
}
