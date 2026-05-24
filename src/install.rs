//! Unified `i-dream install` — bundles Claude Code hook entries and OS-level
//! autostart registration into one idempotent command.
//!
//! This is a thin orchestrator over `hooks::install` and
//! `platform::current::Impl::install_autostart`. The interesting work lives
//! in those modules; this file owns the flag-parsing → action mapping plus
//! the `--print-only` rendering path that doesn't touch the filesystem.

use crate::config::Config;
use crate::hooks;
use anyhow::{Context, Result};
use i_dream::platform::{Platform, current};

/// Options derived from `Cli::Install`'s flags. `hooks_only` and
/// `autostart_only` are mutually exclusive at the clap level.
pub struct InstallOptions {
    pub print_only: bool,
    pub hooks_only: bool,
    pub autostart_only: bool,
}

pub fn run(config: &Config, opts: InstallOptions) -> Result<()> {
    let do_hooks = !opts.autostart_only;
    let do_autostart = !opts.hooks_only;

    let binary = std::env::current_exe()
        .context("could not determine i-dream binary path via current_exe()")?;

    if opts.print_only {
        print_preview(config, &binary, do_hooks, do_autostart)?;
        return Ok(());
    }

    if do_hooks {
        hooks::manage(config, crate::cli::HookAction::Install)?;
    }
    if do_autostart {
        current::Impl::install_autostart(&binary)?;
        println!("Autostart registered for {}", binary.display());
    }
    Ok(())
}

fn print_preview(
    config: &Config,
    binary: &std::path::Path,
    do_hooks: bool,
    do_autostart: bool,
) -> Result<()> {
    if do_autostart {
        println!("=== autostart artifact ===");
        let body = current::Impl::render_autostart(binary)?;
        println!("{body}");
    }

    if do_hooks {
        println!("=== hook entries ===");
        // The set of events install() registers is governed by `config.hooks.*`
        // — mirror that here so the preview tells the truth.
        for (cc_event, signal_event, enabled) in [
            ("SessionStart", "session_start", config.hooks.session_start),
            ("PostToolUse", "post_tool_use", config.hooks.post_tool_use),
            ("Stop", "stop", config.hooks.stop),
            (
                "UserPromptSubmit",
                "user_prompt_submit",
                config.hooks.user_prompt_submit,
            ),
        ] {
            if !enabled {
                continue;
            }
            let cmd = hooks::build_command(signal_event, binary);
            println!("  {cc_event}: {cmd}");
        }
    }

    Ok(())
}
