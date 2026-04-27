//! Bin-side glue for the lib's pure-render `report` module.
//!
//! Pulls live state out of the daemon's store + claude-mem-reader,
//! builds a [`ReportStats`], renders, and writes
//! `~/.claude/subconscious/report.html`. Used by `i-dream open` (manual
//! refresh) and by the daemon's consolidation cycle (best-effort
//! auto-refresh after each cycle).

use crate::config::Config;
use crate::daemon::DaemonState;
use anyhow::{Context, Result};
use chrono::Utc;
use claude_mem_reader::{open_best_effort, types::Transcript};
use i_dream::platform::paths;
use i_dream::report::{render, ObservationLine, ReportStats};
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

const RECENT_OBS_LIMIT: usize = 20;
const RECENT_INSIGHTS_LIMIT: usize = 10;

/// Build the report from current state and write it to the canonical
/// path. Returns the path so `i-dream open` can hand it to the
/// platform's browser-launcher.
pub fn refresh(config: &Config, state: &DaemonState) -> Result<PathBuf> {
    let html = render(&build_stats(config, state));
    let path = paths::report_html();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, html).with_context(|| format!("write report to {}", path.display()))?;
    Ok(path)
}

fn build_stats(config: &Config, state: &DaemonState) -> ReportStats {
    let recent_insights = read_recent_insights(config);
    let recent_observations = read_recent_observations(config);

    ReportStats {
        last_consolidation: state.last_consolidation.map(|t| t.to_rfc3339()),
        total_cycles: state.total_cycles,
        total_tokens_used: state.total_tokens_used,
        last_activity: state.last_activity.map(|t| t.to_rfc3339()),
        output_tokens_5h: state.usage.as_ref().map(|u| u.output_tokens_5h),
        output_tokens_7d: state.usage.as_ref().map(|u| u.output_tokens_7d),
        recent_insights,
        recent_observations,
        generated_at: Utc::now().to_rfc3339(),
    }
}

fn read_recent_insights(config: &Config) -> Vec<String> {
    // Convention used by the dreaming module: top-level bullet headlines
    // in `dreams/insights.md`. We grep for "- " prefixes and take the
    // most recent N. If the file doesn't exist (no cycle has run yet),
    // an empty list is the correct answer.
    let path = config.data_dir().join("dreams").join("insights.md");
    let content = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let mut lines: Vec<String> = content
        .lines()
        .filter_map(|l| {
            let t = l.trim();
            t.strip_prefix("- ").map(|s| s.to_string())
        })
        .collect();
    lines.reverse();
    lines.truncate(RECENT_INSIGHTS_LIMIT);
    lines
}

fn read_recent_observations(_config: &Config) -> Vec<ObservationLine> {
    let db = paths::claude_mem_db();
    let projects = paths::home_dir().join(".claude").join("projects");
    let reader = open_best_effort(&db, &projects);
    let obs = match reader.observations_since(UNIX_EPOCH) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let take = obs.len().saturating_sub(RECENT_OBS_LIMIT);
    obs.into_iter()
        .skip(take)
        .rev()
        .map(|o| ObservationLine {
            kind: o.kind,
            text: o.text,
            created_at: o.created_at,
        })
        .collect()
}
