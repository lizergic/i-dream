//! Hook management — install, uninstall, and check Claude Code hooks.
//!
//! Hooks register entries in `~/.claude/settings.json` that point at
//! the i-dream binary's `signal` subcommand. Claude Code invokes the
//! command with the hook event's JSON payload on stdin; the signal
//! subcommand merges optional sentiment analysis (UserPromptSubmit
//! only) and writes a touch-file under `~/.claude/subconscious/signals/`
//! that the daemon drains on its 1-second poll. The whole pipe is
//! cross-platform — no bash, no Python, no Unix sockets.

use crate::cli::HookAction;
use crate::config::{expand_tilde, Config};
use anyhow::{Context, Result};
use serde_json::Value;
use std::path::{Path, PathBuf};
use tracing::info;

/// Manage hook lifecycle.
pub fn manage(config: &Config, action: HookAction) -> Result<()> {
    match action {
        HookAction::Install => install(config),
        HookAction::Uninstall => uninstall(config),
        HookAction::Status => {
            let status = status(config)?;
            println!("{status}");
            Ok(())
        }
    }
}

/// Install i-dream hooks into Claude Code settings.
fn install(config: &Config) -> Result<()> {
    let bin = current_exe_path()?;
    let settings_path = expand_tilde(Path::new("~/.claude/settings.json"));
    if let Some(parent) = settings_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut settings: Value = if settings_path.exists() {
        let content = std::fs::read_to_string(&settings_path)?;
        serde_json::from_str(&content)?
    } else {
        serde_json::json!({})
    };

    let hooks = settings
        .as_object_mut()
        .context("settings.json is not an object")?
        .entry("hooks")
        .or_insert_with(|| serde_json::json!({}));

    let hooks_obj = hooks.as_object_mut().context("hooks is not an object")?;

    if config.hooks.session_start {
        add_hook_entry(
            hooks_obj,
            "SessionStart",
            &signal_command(&bin, "session_start", false),
        );
    }
    if config.hooks.post_tool_use {
        add_hook_entry(
            hooks_obj,
            "PostToolUse",
            &signal_command(&bin, "post_tool_use", false),
        );
    }
    if config.hooks.stop {
        add_hook_entry(
            hooks_obj,
            "Stop",
            &signal_command(&bin, "stop", false),
        );
    }
    if config.hooks.user_prompt_submit {
        // UserPromptSubmit gets sentiment analysis so the daemon sees
        // frustration / correction / positivity fields without making
        // a second pass over the prompt.
        add_hook_entry(
            hooks_obj,
            "UserPromptSubmit",
            &signal_command(&bin, "user_prompt_submit", true),
        );
    }

    let content = serde_json::to_string_pretty(&settings)?;
    std::fs::write(&settings_path, content)?;

    info!("Hooks installed successfully");
    println!("Hooks installed into {}", settings_path.display());
    Ok(())
}

/// Remove i-dream hooks from Claude Code settings.
fn uninstall(config: &Config) -> Result<()> {
    let _ = config; // current uninstaller is binary-path-based; config kept for future per-event opts
    let bin = current_exe_path()?;
    let settings_path = expand_tilde(Path::new("~/.claude/settings.json"));
    if !settings_path.exists() {
        println!("No settings.json found — nothing to uninstall");
        return Ok(());
    }

    let content = std::fs::read_to_string(&settings_path)?;
    let mut settings: Value = serde_json::from_str(&content)?;

    if let Some(hooks) = settings.get_mut("hooks").and_then(|h| h.as_object_mut()) {
        let bin_str = bin.to_string_lossy().to_string();

        for (_event, entries) in hooks.iter_mut() {
            if let Some(arr) = entries.as_array_mut() {
                arr.retain(|entry| {
                    entry
                        .get("command")
                        .and_then(|c| c.as_str())
                        .map(|cmd| !cmd.contains(&bin_str) && !is_legacy_idream_command(cmd))
                        .unwrap_or(true)
                });
            }
        }
    }

    let content = serde_json::to_string_pretty(&settings)?;
    std::fs::write(&settings_path, content)?;

    info!("Hooks uninstalled");
    println!("Hooks removed from {}", settings_path.display());
    Ok(())
}

/// Check hook installation status.
fn status(config: &Config) -> Result<String> {
    let _ = config;
    let bin = current_exe_path()?;
    let settings_path = expand_tilde(Path::new("~/.claude/settings.json"));
    let mut out = String::new();

    if !settings_path.exists() {
        return Ok("No settings.json found — hooks not installed".into());
    }

    let content = std::fs::read_to_string(&settings_path)?;
    let settings: Value = serde_json::from_str(&content)?;
    let bin_str = bin.to_string_lossy().to_string();

    let check_events = ["SessionStart", "PostToolUse", "Stop", "UserPromptSubmit"];

    for event in &check_events {
        let installed = settings
            .get("hooks")
            .and_then(|h| h.get(event))
            .and_then(|entries| entries.as_array())
            .map(|arr| {
                arr.iter().any(|entry| {
                    entry
                        .get("command")
                        .and_then(|c| c.as_str())
                        .map(|cmd| {
                            cmd.contains(&bin_str) || is_legacy_idream_command(cmd)
                        })
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);

        let status = if installed { "installed" } else { "not installed" };
        out.push_str(&format!("  {event}: {status}\n"));
    }

    Ok(out)
}

fn add_hook_entry(hooks: &mut serde_json::Map<String, Value>, event: &str, command: &str) {
    let entry = serde_json::json!({
        "type": "command",
        "command": command
    });

    let arr = hooks
        .entry(event)
        .or_insert_with(|| serde_json::json!([]))
        .as_array_mut()
        .unwrap();

    let already_exists = arr.iter().any(|e| {
        e.get("command")
            .and_then(|c| c.as_str())
            .map(|cmd| cmd == command)
            .unwrap_or(false)
    });

    if !already_exists {
        arr.push(entry);
    }
}

/// Build the command-line string written into settings.json.
///
/// `<i-dream-path> signal <event> --stdin [--analyze-sentiment]`
///
/// `--stdin` is always used: Claude Code writes the hook event payload
/// to the hook's stdin, so we read it there. `analyze_sentiment` is
/// only set for UserPromptSubmit, where we want to enrich the payload
/// with frustration / correction / positivity fields before the daemon
/// sees it.
fn signal_command(bin: &Path, event: &str, analyze_sentiment: bool) -> String {
    let bin_str = quote_path(bin);
    let mut cmd = format!("{bin_str} signal {event} --stdin");
    if analyze_sentiment {
        cmd.push_str(" --analyze-sentiment");
    }
    cmd
}

/// Quote a path for shell safety. Only quotes when the path contains
/// whitespace; the daemon binary path on Windows often lives under
/// `C:\Program Files\` etc.
fn quote_path(p: &Path) -> String {
    let s = p.display().to_string();
    if s.chars().any(char::is_whitespace) {
        format!("\"{s}\"")
    } else {
        s
    }
}

/// Detect a legacy `bash <path>/<event>.sh` hook entry from before
/// Phase E.5. We treat these as i-dream hooks during uninstall/status
/// so users upgrading from the bash-script era have a clean migration.
fn is_legacy_idream_command(cmd: &str) -> bool {
    cmd.contains("subconscious/hooks/")
        || cmd.contains("subconscious\\hooks\\")
        || cmd.contains("subconscious/hooks\\")
        || cmd.contains("subconscious\\hooks/")
}

fn current_exe_path() -> Result<PathBuf> {
    Ok(std::env::current_exe()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── add_hook_entry: idempotence + JSON shape ────────────────
    // settings.json is the user's source of truth. Getting the JSON
    // shape wrong means Claude Code silently ignores the hooks; getting
    // idempotence wrong means duplicate entries pile up on every
    // re-install.

    #[test]
    fn add_hook_creates_entry_with_correct_format() {
        let mut hooks = serde_json::Map::new();
        let cmd = "/usr/local/bin/i-dream signal session_start --stdin";

        add_hook_entry(&mut hooks, "SessionStart", cmd);

        let arr = hooks["SessionStart"].as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["type"], "command");
        assert_eq!(arr[0]["command"].as_str().unwrap(), cmd);
    }

    #[test]
    fn add_hook_is_idempotent() {
        let mut hooks = serde_json::Map::new();
        let cmd = "/usr/local/bin/i-dream signal post_tool_use --stdin";

        add_hook_entry(&mut hooks, "PostToolUse", cmd);
        add_hook_entry(&mut hooks, "PostToolUse", cmd);
        add_hook_entry(&mut hooks, "PostToolUse", cmd);

        let arr = hooks["PostToolUse"].as_array().unwrap();
        assert_eq!(arr.len(), 1, "duplicate entries must not be created");
    }

    #[test]
    fn add_hook_preserves_existing_entries() {
        let mut hooks = serde_json::Map::new();
        hooks.insert(
            "SessionStart".into(),
            serde_json::json!([
                { "type": "command", "command": "bash /other-tool/hook.sh" }
            ]),
        );

        let cmd = "/usr/local/bin/i-dream signal session_start --stdin";
        add_hook_entry(&mut hooks, "SessionStart", cmd);

        let arr = hooks["SessionStart"].as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert!(
            arr[0]["command"].as_str().unwrap().contains("other-tool"),
            "original hook should be first"
        );
    }

    #[test]
    fn add_hook_creates_array_if_event_missing() {
        let mut hooks = serde_json::Map::new();
        let cmd = "/usr/local/bin/i-dream signal stop --stdin";
        add_hook_entry(&mut hooks, "Stop", cmd);

        assert!(hooks.contains_key("Stop"));
        let arr = hooks["Stop"].as_array().unwrap();
        assert_eq!(arr.len(), 1);
    }

    // ── signal_command: shell formatting ────────────────────────

    #[test]
    fn signal_command_quotes_paths_with_spaces() {
        let p = std::path::Path::new("C:/Program Files/i-dream/i-dream.exe");
        let cmd = signal_command(p, "session_start", false);
        assert!(
            cmd.starts_with('"'),
            "path with spaces must be quoted: {cmd}"
        );
        assert!(cmd.ends_with("signal session_start --stdin"));
    }

    #[test]
    fn signal_command_does_not_quote_simple_paths() {
        let p = std::path::Path::new("/usr/local/bin/i-dream");
        let cmd = signal_command(p, "session_start", false);
        assert!(cmd.starts_with("/usr/local/bin/i-dream"));
    }

    #[test]
    fn signal_command_for_user_prompt_submit_adds_sentiment_flag() {
        let p = std::path::Path::new("/usr/local/bin/i-dream");
        let cmd = signal_command(p, "user_prompt_submit", true);
        assert!(cmd.contains("--analyze-sentiment"));
        assert!(cmd.contains("--stdin"));
    }

    // ── legacy detection ────────────────────────────────────────

    #[test]
    fn is_legacy_idream_command_recognizes_old_bash_scripts() {
        assert!(is_legacy_idream_command(
            "bash /home/u/.claude/subconscious/hooks/session-start.sh"
        ));
        assert!(is_legacy_idream_command(
            "bash C:\\Users\\u\\.claude\\subconscious\\hooks\\stop.sh"
        ));
        assert!(!is_legacy_idream_command("bash /other-tool/hook.sh"));
    }
}
