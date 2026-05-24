//! Integration tests for the unified `i-dream install` command.
//!
//! `--print-only` is the only mode it's safe to exercise from an automated
//! test — the unflagged form mutates `~/.claude/settings.json` and registers
//! the daemon with Task Scheduler / launchd / systemd. Those are validated
//! manually per the MANUAL_E2E checklist.

use assert_cmd::Command;
use predicates::prelude::*;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn sandbox() -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let data_dir = dir.path().join(".claude/subconscious");
    std::fs::create_dir_all(&data_dir).unwrap();
    (dir, data_dir)
}

fn cmd_in(home: &Path) -> Command {
    let mut cmd = Command::cargo_bin("i-dream").unwrap();
    cmd.env("HOME", home)
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("XDG_DATA_HOME")
        .env_remove("XDG_CACHE_HOME");
    #[cfg(windows)]
    cmd.env("USERPROFILE", home);
    cmd
}

#[test]
fn install_print_only_emits_autostart_artifact() {
    // On any OS the artifact body should be present in stdout — the actual
    // wording differs (Task XML / plist / unit), so we match on the
    // section header that's identical across all three.
    let (dir, _) = sandbox();
    let stdout = cmd_in(dir.path())
        .args(["install", "--print-only"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(stdout).unwrap();
    assert!(
        s.contains("=== autostart artifact ==="),
        "missing autostart section in: {s}"
    );

    // Per-OS spot check on the artifact body.
    #[cfg(target_os = "windows")]
    assert!(s.contains("<Task version"), "expected Task XML body");
    #[cfg(target_os = "macos")]
    assert!(s.contains("<plist version"), "expected launchd plist body");
    #[cfg(target_os = "linux")]
    assert!(s.contains("[Service]"), "expected systemd unit body");
}

#[test]
fn install_print_only_lists_hook_command_strings() {
    let (dir, _) = sandbox();
    let stdout = cmd_in(dir.path())
        .args(["install", "--print-only"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(stdout).unwrap();

    assert!(s.contains("=== hook entries ==="));
    // Each event the default config enables should appear with the
    // direct-invocation command shape.
    assert!(s.contains("SessionStart: "));
    assert!(s.contains("PostToolUse: "));
    assert!(s.contains("Stop: "));
    assert!(s.contains("UserPromptSubmit: "));
    assert!(s.contains("signal session_start --stdin"));
    assert!(s.contains("signal user_prompt_submit --stdin --analyze-sentiment"));
}

#[test]
fn install_print_only_does_not_modify_settings_json() {
    let (dir, _) = sandbox();
    cmd_in(dir.path())
        .args(["install", "--print-only"])
        .assert()
        .success();

    let settings = dir.path().join(".claude/settings.json");
    assert!(
        !settings.exists(),
        "--print-only must not create settings.json"
    );
}

#[test]
fn install_autostart_only_print_only_skips_hooks_section() {
    let (dir, _) = sandbox();
    let stdout = cmd_in(dir.path())
        .args(["install", "--print-only", "--autostart-only"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(stdout).unwrap();

    assert!(s.contains("=== autostart artifact ==="));
    assert!(
        !s.contains("=== hook entries ==="),
        "--autostart-only must skip the hook section"
    );
}

#[test]
fn install_hooks_only_print_only_skips_autostart_section() {
    let (dir, _) = sandbox();
    let stdout = cmd_in(dir.path())
        .args(["install", "--print-only", "--hooks-only"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let s = String::from_utf8(stdout).unwrap();

    assert!(s.contains("=== hook entries ==="));
    assert!(
        !s.contains("=== autostart artifact ==="),
        "--hooks-only must skip the autostart section"
    );
}

#[test]
fn install_rejects_mutually_exclusive_flags() {
    let (dir, _) = sandbox();
    cmd_in(dir.path())
        .args(["install", "--hooks-only", "--autostart-only"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("cannot be used with"));
}
