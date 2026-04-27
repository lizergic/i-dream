//! Windows autostart via Task Scheduler (`schtasks /Create /XML`).
//!
//! Trigger: LogonTrigger for the current user, RestartOnFailure 1m × 3 retries,
//! Hidden execution, LeastPrivilege RunLevel — no admin elevation required.
//! Daemon ideally compiled with `windows_subsystem = "windows"` to avoid a
//! console flash; that attribute lives on the daemon binary entrypoint
//! (deferred — see Phase A Task A7 in the plan; needs a CLI/daemon split first).

use super::{paths, AutostartStatus, Platform};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const TASK_NAME: &str = "i-dream";

pub fn build_task_xml(binary: &Path, username: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.4" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{username}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
      <UserId>{username}</UserId>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RestartOnFailure>
      <Interval>PT1M</Interval>
      <Count>3</Count>
    </RestartOnFailure>
    <Hidden>true</Hidden>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{}</Command>
      <Arguments>start</Arguments>
    </Exec>
  </Actions>
</Task>
"#,
        binary.display()
    )
}

fn current_username() -> anyhow::Result<String> {
    Ok(std::env::var("USERNAME")?)
}

fn xml_temp_path() -> PathBuf {
    paths::logs_dir().join("task-install.xml")
}

pub struct Impl;

impl Platform for Impl {
    fn install_autostart(binary_path: &Path) -> anyhow::Result<()> {
        let user = current_username()?;
        let xml = build_task_xml(binary_path, &user);
        let tmp = xml_temp_path();
        fs::create_dir_all(tmp.parent().unwrap())?;
        fs::write(&tmp, xml)?;

        let status = Command::new("schtasks")
            .args([
                "/Create",
                "/TN",
                TASK_NAME,
                "/XML",
                tmp.to_str().unwrap(),
                "/F", // overwrite existing
            ])
            .status()?;

        if !status.success() {
            anyhow::bail!("schtasks /Create failed (exit {:?})", status.code());
        }
        Ok(())
    }

    fn uninstall_autostart() -> anyhow::Result<()> {
        let _ = Command::new("schtasks")
            .args(["/Delete", "/TN", TASK_NAME, "/F"])
            .status()?;
        // Treat "not registered" as success — uninstall is idempotent.
        Ok(())
    }

    fn autostart_status() -> AutostartStatus {
        let out = Command::new("schtasks")
            .args(["/Query", "/TN", TASK_NAME])
            .output();
        match out {
            Ok(o) if o.status.success() => AutostartStatus::Registered,
            Ok(_) => AutostartStatus::NotRegistered,
            Err(e) => AutostartStatus::Unknown(e.to_string()),
        }
    }

    fn open_in_browser(path: &Path) -> anyhow::Result<()> {
        // `start` is a cmd.exe builtin; the empty "" is the (unused) window title arg.
        Command::new("cmd")
            .args(["/C", "start", ""])
            .arg(path)
            .status()?;
        Ok(())
    }

    fn render_autostart(binary_path: &Path) -> anyhow::Result<String> {
        let user = current_username()?;
        Ok(build_task_xml(binary_path, &user))
    }
}

#[cfg(test)]
mod tests {
    use super::build_task_xml;
    use std::path::PathBuf;

    #[test]
    fn xml_contains_binary_path_and_logon_trigger() {
        let xml = build_task_xml(&PathBuf::from(r"C:\tools\i-dream.exe"), "alice");
        assert!(xml.contains(r"C:\tools\i-dream.exe"));
        assert!(xml.contains("LogonTrigger"));
        assert!(xml.contains("<UserId>alice</UserId>"));
        assert!(xml.contains("RestartOnFailure"));
    }
}
