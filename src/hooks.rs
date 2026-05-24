//! Hook management — install, uninstall, and check Claude Code hooks.
//!
//! Each Claude Code hook event maps directly to an invocation of the
//! installed `i-dream` binary:
//!
//!     "<i-dream-path>" signal <event> --stdin [--analyze-sentiment]
//!
//! Claude Code runs the command via the system shell on each event;
//! `i-dream signal --stdin` reads the hook payload, optionally augments
//! it with sentiment analysis, and writes a JSON file the daemon drains.
//!
//! The previous era wrote per-event bash + Python scripts under
//! `<data_dir>/hooks/`; those still exist in the wild and are detected +
//! migrated by `is_legacy_hook_command`.

use crate::cli::HookAction;
use crate::config::{Config, expand_tilde};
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

/// All Claude Code hook events i-dream cares about, in install order.
const HOOK_EVENTS: &[(&str, &str)] = &[
    // (Claude-Code event name, i-dream signal snake-case event)
    ("SessionStart", "session_start"),
    ("PostToolUse", "post_tool_use"),
    ("Stop", "stop"),
    ("UserPromptSubmit", "user_prompt_submit"),
];

/// Build the settings.json `command` string for one hook event. UserPromptSubmit
/// is the only event that gets `--analyze-sentiment` — the others have no
/// `prompt` field to analyze.
pub fn build_command(signal_event: &str, binary: &Path) -> String {
    let quoted = quote_binary(binary);
    if signal_event == "user_prompt_submit" {
        format!("{quoted} signal {signal_event} --stdin --analyze-sentiment")
    } else {
        format!("{quoted} signal {signal_event} --stdin")
    }
}

/// Quote a path for shell execution. Wraps in double quotes only when the
/// path contains a space (avoids quote churn in the common case).
fn quote_binary(binary: &Path) -> String {
    let s = binary.display().to_string();
    if s.contains(' ') {
        format!("\"{s}\"")
    } else {
        s
    }
}

fn resolve_idream_binary() -> Result<PathBuf> {
    std::env::current_exe()
        .context("could not determine i-dream binary path via current_exe()")
}

/// Install i-dream hooks into Claude Code settings.json. Idempotent: any
/// existing i-dream entry (current direct-invocation OR legacy bash script
/// pointing at `<data_dir>/hooks/`) is stripped first, then the current
/// command is registered. Other tools' hooks are preserved.
fn install(config: &Config) -> Result<()> {
    let binary = resolve_idream_binary()?;
    let hooks_dir = config.data_dir().join("hooks");
    let settings_path = expand_tilde(Path::new("~/.claude/settings.json"));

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

    for (cc_event, signal_event) in HOOK_EVENTS {
        let enabled = match *cc_event {
            "SessionStart" => config.hooks.session_start,
            "PostToolUse" => config.hooks.post_tool_use,
            "Stop" => config.hooks.stop,
            "UserPromptSubmit" => config.hooks.user_prompt_submit,
            _ => false,
        };
        if !enabled {
            continue;
        }
        let cmd = build_command(signal_event, &binary);
        upsert_hook_entry(hooks_obj, cc_event, &cmd, &binary, &hooks_dir);
    }

    let content = serde_json::to_string_pretty(&settings)?;
    std::fs::write(&settings_path, content)?;

    info!("Hooks installed successfully");
    println!(
        "Hooks installed into {} (binary: {})",
        settings_path.display(),
        binary.display()
    );
    Ok(())
}

/// Remove i-dream hooks from Claude Code settings. Strips both current
/// direct-invocation entries and legacy bash-script entries.
fn uninstall(config: &Config) -> Result<()> {
    let settings_path = expand_tilde(Path::new("~/.claude/settings.json"));
    if !settings_path.exists() {
        println!("No settings.json found — nothing to uninstall");
        return Ok(());
    }

    let binary = resolve_idream_binary().ok();
    let hooks_dir = config.data_dir().join("hooks");

    let content = std::fs::read_to_string(&settings_path)?;
    let mut settings: Value = serde_json::from_str(&content)?;

    if let Some(hooks) = settings.get_mut("hooks").and_then(|h| h.as_object_mut()) {
        for (_event, entries) in hooks.iter_mut() {
            if let Some(arr) = entries.as_array_mut() {
                arr.retain(|entry| !entry_is_idream(entry, binary.as_deref(), &hooks_dir));
            }
        }
    }

    let content = serde_json::to_string_pretty(&settings)?;
    std::fs::write(&settings_path, content)?;

    info!("Hooks uninstalled");
    println!("Hooks removed from {}", settings_path.display());
    Ok(())
}

/// Check hook installation status. Reports each event as installed if an
/// i-dream entry (current OR legacy) is present.
fn status(config: &Config) -> Result<String> {
    let settings_path = expand_tilde(Path::new("~/.claude/settings.json"));
    let mut out = String::new();

    if !settings_path.exists() {
        return Ok("No settings.json found — hooks not installed".into());
    }

    let content = std::fs::read_to_string(&settings_path)?;
    let settings: Value = serde_json::from_str(&content)?;
    let binary = resolve_idream_binary().ok();
    let hooks_dir = config.data_dir().join("hooks");

    for (cc_event, _) in HOOK_EVENTS {
        let installed = settings
            .get("hooks")
            .and_then(|h| h.get(cc_event))
            .and_then(|entries| entries.as_array())
            .map(|arr| {
                arr.iter()
                    .any(|entry| entry_is_idream(entry, binary.as_deref(), &hooks_dir))
            })
            .unwrap_or(false);

        let label = if installed { "installed" } else { "not installed" };
        out.push_str(&format!("  {cc_event}: {label}\n"));
    }

    Ok(out)
}

/// Insert (or replace) the i-dream entry for one event. Drops any existing
/// i-dream entry first (current OR legacy) so a re-run of `install` after
/// changing the binary path or upgrading from the bash era cleans itself up.
fn upsert_hook_entry(
    hooks: &mut serde_json::Map<String, Value>,
    event: &str,
    command: &str,
    binary: &Path,
    hooks_dir: &Path,
) {
    let arr = hooks
        .entry(event)
        .or_insert_with(|| serde_json::json!([]))
        .as_array_mut()
        .expect("event entry must be an array");

    // Drop existing i-dream entries (current or legacy) before inserting.
    arr.retain(|entry| !entry_is_idream(entry, Some(binary), hooks_dir));

    arr.push(serde_json::json!({
        "hooks": [{
            "type": "command",
            "command": command
        }]
    }));
}

/// True if a settings.json hook-array entry was written by i-dream — either
/// the current direct-invocation form (matched by binary path or generic
/// "i-dream … signal …" shape) or the legacy bash-script form (matched by
/// the data_dir/hooks/ prefix).
fn entry_is_idream(entry: &Value, binary: Option<&Path>, hooks_dir: &Path) -> bool {
    let cmd_matches = |c: &str| {
        is_current_idream_command(c, binary) || is_legacy_idream_command(c, hooks_dir)
    };

    // Wrapped shape: { "hooks": [ { "type": "command", "command": "..." } ] }
    if let Some(inner) = entry.get("hooks").and_then(|h| h.as_array()) {
        return inner.iter().any(|h| {
            h.get("command")
                .and_then(|c| c.as_str())
                .map(cmd_matches)
                .unwrap_or(false)
        });
    }
    // Bare shape (pre-2026-05-02 schema bug). Match in case some user is
    // still upgrading from a very old install.
    entry
        .get("command")
        .and_then(|c| c.as_str())
        .map(cmd_matches)
        .unwrap_or(false)
}

/// Current-era direct-invocation command. Matches by binary substring when
/// available, falling back to the structural signature `"i-dream" + " signal "`
/// for installs where the binary moved between commands.
pub fn is_current_idream_command(cmd: &str, binary: Option<&Path>) -> bool {
    if let Some(b) = binary {
        let bstr = b.display().to_string();
        if !bstr.is_empty() && cmd.contains(&bstr) {
            return true;
        }
    }
    // Structural fallback: every i-dream hook command we ever emit contains
    // the binary name and the `signal <event> --stdin` shape.
    cmd.contains("i-dream") && cmd.contains(" signal ") && cmd.contains("--stdin")
}

/// Legacy bash-script command. Pre-2026-05 the installer wrote per-event
/// scripts under `<data_dir>/hooks/` and registered them as
/// `bash <data_dir>/hooks/<event>.sh`. Detected so the new installer can
/// strip them on upgrade.
pub fn is_legacy_idream_command(cmd: &str, hooks_dir: &Path) -> bool {
    let prefix = hooks_dir.to_string_lossy().to_string();
    if prefix.is_empty() {
        return false;
    }
    cmd.contains(&prefix) && cmd.starts_with("bash ")
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── command rendering ────────────────────────────────────────

    #[test]
    fn build_command_session_start_omits_analyze_sentiment() {
        let cmd = build_command("session_start", Path::new("/usr/local/bin/i-dream"));
        assert_eq!(
            cmd,
            "/usr/local/bin/i-dream signal session_start --stdin"
        );
        assert!(!cmd.contains("--analyze-sentiment"));
    }

    #[test]
    fn build_command_user_prompt_submit_adds_analyze_sentiment() {
        let cmd = build_command("user_prompt_submit", Path::new("/usr/local/bin/i-dream"));
        assert_eq!(
            cmd,
            "/usr/local/bin/i-dream signal user_prompt_submit --stdin --analyze-sentiment"
        );
    }

    #[test]
    fn build_command_quotes_path_with_spaces() {
        let cmd = build_command("stop", Path::new(r"C:\Program Files\i-dream\i-dream.exe"));
        assert!(cmd.starts_with(r#""C:\Program Files\i-dream\i-dream.exe""#));
        assert!(cmd.ends_with(" signal stop --stdin"));
    }

    #[test]
    fn build_command_leaves_path_without_spaces_unquoted() {
        let cmd = build_command("stop", Path::new(r"C:\tools\i-dream.exe"));
        assert_eq!(cmd, r"C:\tools\i-dream.exe signal stop --stdin");
    }

    // ── entry detection ─────────────────────────────────────────

    #[test]
    fn current_command_matched_by_binary_substring() {
        let binary = PathBuf::from("/usr/local/bin/i-dream");
        let cmd = build_command("session_start", &binary);
        assert!(is_current_idream_command(&cmd, Some(&binary)));
    }

    #[test]
    fn current_command_matched_by_structural_fallback_when_binary_unknown() {
        let cmd = "/opt/other/i-dream signal post_tool_use --stdin";
        assert!(is_current_idream_command(cmd, None));
    }

    #[test]
    fn legacy_bash_command_detected() {
        let hooks_dir = PathBuf::from("/home/u/.claude/subconscious/hooks");
        let cmd = "bash /home/u/.claude/subconscious/hooks/session-start.sh";
        assert!(is_legacy_idream_command(cmd, &hooks_dir));
    }

    #[test]
    fn legacy_check_does_not_match_unrelated_bash_command() {
        let hooks_dir = PathBuf::from("/home/u/.claude/subconscious/hooks");
        let cmd = "bash /tmp/other-tool.sh";
        assert!(!is_legacy_idream_command(cmd, &hooks_dir));
    }

    // ── upsert: idempotent, replaces stale, preserves other entries ──

    #[test]
    fn upsert_creates_entry_with_wrapped_shape() {
        let mut hooks = serde_json::Map::new();
        let binary = PathBuf::from("/usr/local/bin/i-dream");
        let hooks_dir = PathBuf::from("/home/u/.claude/subconscious/hooks");
        let cmd = build_command("session_start", &binary);
        upsert_hook_entry(&mut hooks, "SessionStart", &cmd, &binary, &hooks_dir);

        let arr = hooks["SessionStart"].as_array().unwrap();
        assert_eq!(arr.len(), 1);
        let inner = arr[0]["hooks"].as_array().expect("wrapped hooks array");
        assert_eq!(inner.len(), 1);
        assert_eq!(inner[0]["type"], "command");
        assert_eq!(inner[0]["command"], cmd);
    }

    #[test]
    fn upsert_is_idempotent_across_repeated_runs() {
        let mut hooks = serde_json::Map::new();
        let binary = PathBuf::from("/usr/local/bin/i-dream");
        let hooks_dir = PathBuf::from("/home/u/.claude/subconscious/hooks");
        let cmd = build_command("post_tool_use", &binary);

        upsert_hook_entry(&mut hooks, "PostToolUse", &cmd, &binary, &hooks_dir);
        upsert_hook_entry(&mut hooks, "PostToolUse", &cmd, &binary, &hooks_dir);
        upsert_hook_entry(&mut hooks, "PostToolUse", &cmd, &binary, &hooks_dir);

        let arr = hooks["PostToolUse"].as_array().unwrap();
        assert_eq!(arr.len(), 1, "must not duplicate own entries");
    }

    #[test]
    fn upsert_replaces_legacy_bash_entry() {
        let mut hooks = serde_json::Map::new();
        let hooks_dir = PathBuf::from("/home/u/.claude/subconscious/hooks");
        // Simulate a leftover legacy entry from the bash era.
        hooks.insert(
            "SessionStart".into(),
            serde_json::json!([
                {
                    "hooks": [{
                        "type": "command",
                        "command": "bash /home/u/.claude/subconscious/hooks/session-start.sh"
                    }]
                }
            ]),
        );

        let binary = PathBuf::from("/usr/local/bin/i-dream");
        let cmd = build_command("session_start", &binary);
        upsert_hook_entry(&mut hooks, "SessionStart", &cmd, &binary, &hooks_dir);

        let arr = hooks["SessionStart"].as_array().unwrap();
        assert_eq!(arr.len(), 1, "must replace, not append");
        assert_eq!(arr[0]["hooks"][0]["command"], cmd);
    }

    #[test]
    fn upsert_preserves_other_tools_entries() {
        let mut hooks = serde_json::Map::new();
        hooks.insert(
            "SessionStart".into(),
            serde_json::json!([
                {
                    "hooks": [{
                        "type": "command",
                        "command": "bash /other-tool/hook.sh"
                    }]
                }
            ]),
        );

        let binary = PathBuf::from("/usr/local/bin/i-dream");
        let hooks_dir = PathBuf::from("/home/u/.claude/subconscious/hooks");
        let cmd = build_command("session_start", &binary);
        upsert_hook_entry(&mut hooks, "SessionStart", &cmd, &binary, &hooks_dir);

        let arr = hooks["SessionStart"].as_array().unwrap();
        assert_eq!(arr.len(), 2, "other-tool entry must survive");
        // The other-tool entry should remain — order isn't load-bearing but
        // it should still be present somewhere.
        let kept_other_tool = arr.iter().any(|e| {
            e.get("hooks")
                .and_then(|h| h.as_array())
                .map(|inner| {
                    inner.iter().any(|h| {
                        h.get("command")
                            .and_then(|c| c.as_str())
                            .map(|c| c.contains("other-tool"))
                            .unwrap_or(false)
                    })
                })
                .unwrap_or(false)
        });
        assert!(kept_other_tool);
    }

    // ── full install → status round-trip ────────────────────────

    #[test]
    fn entry_is_idream_recognizes_freshly_built_command() {
        let binary = PathBuf::from("/usr/local/bin/i-dream");
        let hooks_dir = PathBuf::from("/home/u/.claude/subconscious/hooks");
        let cmd = build_command("user_prompt_submit", &binary);
        let entry = serde_json::json!({
            "hooks": [{ "type": "command", "command": cmd }]
        });
        assert!(entry_is_idream(&entry, Some(&binary), &hooks_dir));
    }

    #[test]
    fn entry_is_idream_does_not_match_unrelated_entry() {
        let binary = PathBuf::from("/usr/local/bin/i-dream");
        let hooks_dir = PathBuf::from("/home/u/.claude/subconscious/hooks");
        let entry = serde_json::json!({
            "hooks": [{ "type": "command", "command": "bash /other-tool/hook.sh" }]
        });
        assert!(!entry_is_idream(&entry, Some(&binary), &hooks_dir));
    }
}
