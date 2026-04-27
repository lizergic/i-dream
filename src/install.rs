//! Phase E: unified `i-dream install` orchestrator.
//!
//! Wraps the existing `hooks::install` and `Platform::install_autostart`
//! in a single idempotent command so users have one entry point. The
//! `--print-only` flag is the CI-friendly escape hatch — it renders
//! everything the installer would do without touching the filesystem.

use crate::config::Config;
use crate::hooks;
use anyhow::Result;
use i_dream::platform::{self, Platform};
use std::path::PathBuf;

/// Run the unified installer.
///
/// Defaults to installing both halves (hooks + autostart). The
/// `hooks_only` and `autostart_only` flags are mutually-exclusive
/// scope reductions; clap enforces that at parse time. `print_only`
/// short-circuits writes and just emits a human-readable preview to
/// stdout.
pub fn run(
    config: &Config,
    hooks_only: bool,
    autostart_only: bool,
    print_only: bool,
) -> Result<()> {
    let do_hooks = !autostart_only;
    let do_autostart = !hooks_only;

    if print_only {
        if do_hooks {
            print_hooks_section(config)?;
        }
        if do_hooks && do_autostart {
            println!();
        }
        if do_autostart {
            print_autostart_section()?;
        }
        return Ok(());
    }

    if do_hooks {
        hooks::manage(config, crate::cli::HookAction::Install)?;
    }
    if do_autostart {
        let binary = current_exe()?;
        platform::current::Impl::install_autostart(&binary)?;
        println!("Autostart registered ({})", binary.display());
    }
    Ok(())
}

fn print_hooks_section(_config: &Config) -> Result<()> {
    let bin = current_exe()?;
    let bin_str = if bin.display().to_string().chars().any(char::is_whitespace) {
        format!("\"{}\"", bin.display())
    } else {
        bin.display().to_string()
    };
    println!("=== hooks (~/.claude/settings.json) ===");
    let entries: &[(&str, &str)] = &[
        ("SessionStart", "session_start"),
        ("PostToolUse", "post_tool_use"),
        ("UserPromptSubmit", "user_prompt_submit"),
        ("Stop", "stop"),
    ];
    for (event, signal) in entries {
        let extra = if *signal == "user_prompt_submit" {
            " --analyze-sentiment"
        } else {
            ""
        };
        println!("  {event}: {bin_str} signal {signal} --stdin{extra}");
    }
    Ok(())
}

fn print_autostart_section() -> Result<()> {
    let binary = current_exe()?;
    println!("=== autostart artifact ({}) ===", platform_label());
    let body = platform::current::Impl::render_autostart(&binary)?;
    print!("{body}");
    if !body.ends_with('\n') {
        println!();
    }
    Ok(())
}

fn current_exe() -> Result<PathBuf> {
    Ok(std::env::current_exe()?)
}

fn platform_label() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows Task Scheduler"
    } else if cfg!(target_os = "macos") {
        "launchd LaunchAgent"
    } else {
        "systemd --user unit"
    }
}
