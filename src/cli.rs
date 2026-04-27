use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// i-dream: A subconsciousness layer for Claude Code
#[derive(Parser)]
#[command(name = "i-dream", version, about)]
pub struct Cli {
    /// Path to config file
    #[arg(short, long, default_value = "~/.claude/subconscious/config.toml")]
    pub config: PathBuf,

    /// Log level (debug, info, warn, error)
    #[arg(long)]
    pub log_level: Option<String>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Start the i-dream daemon
    Start {
        /// Run as a background daemon
        #[arg(short, long)]
        daemonize: bool,
    },

    /// Stop the running daemon
    Stop,

    /// Show daemon status and module health
    Status,

    /// Manually trigger a dream cycle
    Dream {
        /// Run specific phase only (sws, rem, wake, or all)
        #[arg(default_value = "all")]
        phase: DreamPhase,

        /// Reprocess all sessions from scratch (resets processed state).
        /// Without --modules, resets all modules. With --modules, resets only
        /// the specified modules before running.
        #[arg(long)]
        backlog: bool,

        /// Modules to reset when using --backlog (comma-separated).
        /// Options: dreaming, introspection, metacog, valence, all.
        /// Defaults to "all" if --backlog is used without --modules.
        #[arg(long, value_delimiter = ',')]
        modules: Option<Vec<String>>,
    },

    /// Inspect a module's state and data
    Inspect {
        /// Module name: dreaming, metacog, intuition, introspection, prospective
        module: String,
    },

    /// Manage Claude Code hook integration
    Hooks {
        #[command(subcommand)]
        action: HookAction,
    },

    /// Manage the daemon as a background service (launchd on macOS).
    ///
    /// This installs a launchd LaunchAgent that keeps the daemon
    /// running across reboots, restarts it if it crashes, and captures
    /// its stderr into the rolling log directory.
    Service {
        #[command(subcommand)]
        action: ServiceAction,
    },

    /// Generate an HTML dashboard snapshot of the subconscious store.
    Dashboard {
        /// Suppress opening the dashboard in the default browser.
        #[arg(long)]
        no_open: bool,
        /// Run the test suite and bake pass/fail results into the dashboard.
        #[arg(long)]
        run_tests: bool,
    },

    /// Show current configuration
    Config,

    /// Refresh the subconscious report and open it in the default
    /// browser. The report lives at `~/.claude/subconscious/report.html`
    /// and is also auto-rewritten at the end of every consolidation
    /// cycle. This subcommand always regenerates first so users see a
    /// fresh page.
    Open,

    /// One-shot installer: registers hooks + autostart in a single
    /// idempotent step. `--print-only` previews the artifacts (plist /
    /// task XML / systemd unit, plus the hook script paths) without
    /// touching the filesystem.
    Install {
        /// Skip autostart registration; only install hooks.
        #[arg(long, conflicts_with = "autostart_only")]
        hooks_only: bool,

        /// Skip hooks; only register autostart.
        #[arg(long, conflicts_with = "hooks_only")]
        autostart_only: bool,

        /// Don't write anything — just print what would be installed.
        #[arg(long)]
        print_only: bool,
    },

    /// Emit a signal to the running daemon (used by hook scripts).
    ///
    /// Writes a small JSON file under `~/.claude/subconscious/signals/`.
    /// The daemon drains and dispatches these on each poll, replacing
    /// the Unix-socket hook channel on platforms where it isn't
    /// available (Windows) and serving as a single transport everywhere
    /// else.
    ///
    /// Hook scripts pass Claude Code's hook payload via `--stdin`
    /// (Claude Code writes it to the hook's stdin). For
    /// `user_prompt_submit`, add `--analyze-sentiment` to enrich the
    /// payload with the same frustration / correction / positivity
    /// fields that the legacy Unix-socket hook computed inline.
    Signal {
        /// Event name: session_start, user_prompt_submit, post_tool_use, stop, session_end
        event: String,
        /// JSON payload (defaults to `{}`)
        #[arg(long, default_value = "{}")]
        payload: String,
        /// Read JSON payload from stdin instead of `--payload`. If
        /// stdin is empty or not a TTY-less stream, the `--payload`
        /// value is used.
        #[arg(long)]
        stdin: bool,
        /// Run the prompt-sentiment analyzer and merge its fields into
        /// the payload. The payload (after `--stdin` resolution) must
        /// contain a `prompt` string field.
        #[arg(long)]
        analyze_sentiment: bool,
    },

    /// Prune oldest entries from JSONL stores to reclaim disk space.
    ///
    /// Removes the oldest events/activity/signals/journal entries so each
    /// file stays within its keep limit. Use --dry-run to preview counts
    /// without making changes.
    Prune {
        /// Preview what would be removed without actually modifying any files.
        #[arg(long)]
        dry_run: bool,

        /// Maximum hook events to keep in logs/events.jsonl.
        #[arg(long, default_value_t = 10_000)]
        keep_events: usize,

        /// Maximum metacog activity entries to keep in metacog/activity.jsonl.
        #[arg(long, default_value_t = 10_000)]
        keep_activity: usize,

        /// Maximum signal entries to keep in logs/signals.jsonl.
        #[arg(long, default_value_t = 5_000)]
        keep_signals: usize,

        /// Maximum dream journal entries to keep in dreams/journal.jsonl.
        #[arg(long, default_value_t = 100)]
        keep_journal: usize,
    },
}

#[derive(Clone, Debug, clap::ValueEnum)]
pub enum DreamPhase {
    Sws,
    Rem,
    Wake,
    All,
}

#[derive(Subcommand)]
pub enum HookAction {
    /// Install hooks into Claude Code settings
    Install,
    /// Remove hooks from Claude Code settings
    Uninstall,
    /// Show hook status
    Status,
}

#[derive(Subcommand)]
pub enum ServiceAction {
    /// Install the LaunchAgent and bootstrap it into launchd
    Install,
    /// Bootout the LaunchAgent and remove the plist
    Uninstall,
    /// Start (or restart) the installed service via launchctl kickstart
    Start,
    /// Stop the service via launchctl stop (the agent will NOT auto-restart)
    Stop,
    /// Show launchctl print + PID-file liveness
    Status,
    /// Tail the latest rolling log file
    Logs {
        /// Number of lines to show from the end (default: 50)
        #[arg(short, long, default_value_t = 50)]
        lines: usize,
    },
}
