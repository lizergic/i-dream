//! Phase E integration tests for `i-dream install`.
//!
//! These tests exercise the `--print-only` mode end-to-end through the
//! built binary so the contract (argparse, exit codes, output content)
//! is locked. Real `install` (without `--print-only`) is NOT tested
//! here because it modifies the system (Task Scheduler / launchctl /
//! systemd registration); Phase H covers manual E2E verification.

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
    cmd
}

#[test]
fn install_print_only_emits_autostart_artifact() {
    // The exact platform marker varies — pick one we know lands on this OS.
    let (dir, _data_dir) = sandbox();

    let expected_marker = if cfg!(target_os = "macos") {
        "<plist"
    } else if cfg!(target_os = "windows") {
        "LogonTrigger"
    } else {
        "[Unit]"
    };

    cmd_in(dir.path())
        .args(["install", "--print-only"])
        .assert()
        .success()
        .stdout(predicate::str::contains(expected_marker));
}

#[test]
fn install_print_only_lists_hook_signal_commands() {
    let (dir, _data_dir) = sandbox();
    cmd_in(dir.path())
        .args(["install", "--print-only"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("signal session_start --stdin")
                .and(predicate::str::contains("signal post_tool_use --stdin"))
                .and(predicate::str::contains(
                    "signal user_prompt_submit --stdin --analyze-sentiment",
                ))
                .and(predicate::str::contains("signal stop --stdin")),
        );
}

#[test]
fn install_print_only_does_not_modify_settings_json() {
    // `--print-only` must be a pure-output operation. The user's
    // ~/.claude/settings.json (sandbox) must stay untouched.
    let (dir, _data_dir) = sandbox();
    let settings_path = dir.path().join(".claude/settings.json");
    assert!(!settings_path.exists(), "preflight: sandbox starts clean");

    cmd_in(dir.path())
        .args(["install", "--print-only"])
        .assert()
        .success();

    assert!(
        !settings_path.exists(),
        "--print-only must not write settings.json"
    );
}

#[test]
fn install_autostart_only_print_only_skips_hooks_section() {
    let (dir, _data_dir) = sandbox();
    cmd_in(dir.path())
        .args(["install", "--print-only", "--autostart-only"])
        .assert()
        .success()
        // Autostart-only output should NOT mention any hook signal command.
        .stdout(predicate::str::contains("signal session_start").not())
        .stdout(predicate::str::contains("Autostart").or(predicate::str::contains("LogonTrigger")
            .or(predicate::str::contains("<plist"))
            .or(predicate::str::contains("[Unit]"))));
}

#[test]
fn install_hooks_only_print_only_skips_autostart_section() {
    let (dir, _data_dir) = sandbox();

    let autostart_marker = if cfg!(target_os = "macos") {
        "<plist"
    } else if cfg!(target_os = "windows") {
        "LogonTrigger"
    } else {
        "[Unit]"
    };

    cmd_in(dir.path())
        .args(["install", "--print-only", "--hooks-only"])
        .assert()
        .success()
        .stdout(predicate::str::contains(autostart_marker).not())
        .stdout(predicate::str::contains("signal session_start --stdin"));
}
