//! Static HTML report generator.
//!
//! Phase F. Produces a single self-contained HTML page meant to live at
//! `~/.claude/subconscious/report.html` and be opened with `i-dream open`.
//! No JavaScript, no remote fonts, no CDN — the file is portable, can
//! be emailed, archived, or viewed offline.
//!
//! Inputs come in via [`ReportStats`] so the renderer is decoupled from
//! the daemon's state structure. The bin populates a `ReportStats` from
//! `DaemonState` + recent claude-mem observations and calls [`render`].

use serde::{Deserialize, Serialize};

/// One row in the recent-observations table.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservationLine {
    pub kind: String,
    pub text: String,
    pub created_at: String,
}

/// Everything the report card needs to render. Keep this flat so a
/// stale field is obvious in code review and so the renderer stays
/// decoupled from `DaemonState`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportStats {
    pub last_consolidation: Option<String>,
    pub total_cycles: u64,
    pub total_tokens_used: u64,
    pub last_activity: Option<String>,
    pub output_tokens_5h: Option<u64>,
    pub output_tokens_7d: Option<u64>,
    pub recent_insights: Vec<String>,
    pub recent_observations: Vec<ObservationLine>,
    pub generated_at: String,
}

/// Render the report as a complete HTML5 document. Pure function of
/// the input — calling twice with equal `stats` yields equal strings.
pub fn render(stats: &ReportStats) -> String {
    let mut out = String::with_capacity(8 * 1024);
    out.push_str("<!DOCTYPE html>\n");
    out.push_str("<html lang=\"en\">\n<head>\n");
    out.push_str("<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str("<title>i-dream — subconscious report</title>\n");
    out.push_str("<style>");
    out.push_str(STYLE);
    out.push_str("</style>\n");
    out.push_str("</head>\n<body>\n");

    render_header(&mut out, stats);
    render_state_card(&mut out, stats);
    render_usage_card(&mut out, stats);
    render_insights(&mut out, stats);
    render_observations(&mut out, stats);
    render_footer(&mut out, stats);

    out.push_str("</body>\n</html>\n");
    out
}

fn render_header(out: &mut String, stats: &ReportStats) {
    out.push_str("<header><h1>i-dream</h1>");
    out.push_str("<p class=\"sub\">subconscious snapshot &middot; generated ");
    out.push_str(&escape(&stats.generated_at));
    out.push_str("</p></header>\n");
}

fn render_state_card(out: &mut String, stats: &ReportStats) {
    out.push_str("<section class=\"card\"><h2>Daemon</h2>\n<dl>\n");
    out.push_str("<dt>Total cycles</dt><dd>");
    out.push_str(&stats.total_cycles.to_string());
    out.push_str("</dd>\n");
    out.push_str("<dt>Total tokens</dt><dd>");
    out.push_str(&format_thousands(stats.total_tokens_used));
    out.push_str("</dd>\n");
    out.push_str("<dt>Last consolidation</dt><dd>");
    out.push_str(&optional(&stats.last_consolidation));
    out.push_str("</dd>\n");
    out.push_str("<dt>Last activity</dt><dd>");
    out.push_str(&optional(&stats.last_activity));
    out.push_str("</dd>\n</dl></section>\n");
}

fn render_usage_card(out: &mut String, stats: &ReportStats) {
    if stats.output_tokens_5h.is_none() && stats.output_tokens_7d.is_none() {
        return;
    }
    out.push_str("<section class=\"card\"><h2>Token usage</h2>\n<dl>\n");
    if let Some(v) = stats.output_tokens_5h {
        out.push_str("<dt>Last 5 hours</dt><dd>");
        out.push_str(&format_thousands(v));
        out.push_str("</dd>\n");
    }
    if let Some(v) = stats.output_tokens_7d {
        out.push_str("<dt>Last 7 days</dt><dd>");
        out.push_str(&format_thousands(v));
        out.push_str("</dd>\n");
    }
    out.push_str("</dl></section>\n");
}

fn render_insights(out: &mut String, stats: &ReportStats) {
    out.push_str("<section class=\"card\"><h2>Recent insights</h2>\n");
    if stats.recent_insights.is_empty() {
        out.push_str("<p class=\"empty\">No insights yet.</p>\n");
    } else {
        out.push_str("<ul>\n");
        for line in &stats.recent_insights {
            out.push_str("<li>");
            out.push_str(&escape(line));
            out.push_str("</li>\n");
        }
        out.push_str("</ul>\n");
    }
    out.push_str("</section>\n");
}

fn render_observations(out: &mut String, stats: &ReportStats) {
    out.push_str("<section class=\"card\"><h2>Recent observations</h2>\n");
    if stats.recent_observations.is_empty() {
        out.push_str("<p class=\"empty\">No observations yet.</p>\n");
    } else {
        out.push_str("<table><thead><tr><th>When</th><th>Kind</th><th>What</th></tr></thead>\n<tbody>\n");
        for o in &stats.recent_observations {
            out.push_str("<tr><td class=\"ts\">");
            out.push_str(&escape(&o.created_at));
            out.push_str("</td><td class=\"kind\">");
            out.push_str(&escape(&o.kind));
            out.push_str("</td><td>");
            out.push_str(&escape(&o.text));
            out.push_str("</td></tr>\n");
        }
        out.push_str("</tbody></table>\n");
    }
    out.push_str("</section>\n");
}

fn render_footer(out: &mut String, stats: &ReportStats) {
    out.push_str("<footer>refreshed ");
    out.push_str(&escape(&stats.generated_at));
    out.push_str("</footer>\n");
}

fn optional(s: &Option<String>) -> String {
    match s {
        Some(v) => escape(v),
        None => "<span class=\"empty\">—</span>".to_string(),
    }
}

fn format_thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out.chars().rev().collect()
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

const STYLE: &str = r#"
:root { color-scheme: light dark; }
body {
  font: 15px/1.5 system-ui, -apple-system, "Segoe UI", sans-serif;
  margin: 0;
  padding: 2rem;
  max-width: 60rem;
  margin-inline: auto;
  background: #fafaf8;
  color: #222;
}
@media (prefers-color-scheme: dark) {
  body { background: #181818; color: #ddd; }
  .card { background: #222; border-color: #333; }
  th { background: #2a2a2a; }
  td.kind { background: #2a2a2a; }
  footer { color: #888; }
}
header { margin-bottom: 1.5rem; }
header h1 { margin: 0; font-size: 1.6rem; }
.sub { margin: 0; color: #777; font-size: 0.9rem; }
.card {
  background: #fff;
  border: 1px solid #e0e0e0;
  border-radius: 6px;
  padding: 1rem 1.25rem;
  margin-bottom: 1rem;
}
.card h2 {
  margin: 0 0 0.5rem 0;
  font-size: 1rem;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: #555;
}
dl { display: grid; grid-template-columns: max-content 1fr; gap: 0.25rem 1rem; margin: 0; }
dt { font-weight: 600; }
dd { margin: 0; }
.empty { color: #999; font-style: italic; }
ul { margin: 0; padding-left: 1.25rem; }
li { margin-bottom: 0.25rem; }
table { width: 100%; border-collapse: collapse; font-size: 0.92rem; }
th, td { text-align: left; padding: 0.35rem 0.5rem; vertical-align: top; }
th { background: #f0f0f0; font-weight: 600; font-size: 0.85rem; text-transform: uppercase; letter-spacing: 0.04em; }
td.ts { color: #777; white-space: nowrap; font-variant-numeric: tabular-nums; }
td.kind { background: #f5f5f3; font-family: ui-monospace, "Cascadia Code", monospace; font-size: 0.85rem; }
footer { margin-top: 2rem; color: #888; font-size: 0.85rem; text-align: center; }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_handles_html_special_chars() {
        assert_eq!(escape("a & b"), "a &amp; b");
        assert_eq!(escape("<script>"), "&lt;script&gt;");
        assert_eq!(escape("\"quoted\""), "&quot;quoted&quot;");
        assert_eq!(escape("it's"), "it&#39;s");
    }

    #[test]
    fn escape_passes_safe_chars() {
        assert_eq!(escape("normal text 123"), "normal text 123");
    }

    #[test]
    fn format_thousands_inserts_separators() {
        assert_eq!(format_thousands(0), "0");
        assert_eq!(format_thousands(999), "999");
        assert_eq!(format_thousands(1_000), "1,000");
        assert_eq!(format_thousands(1_234_567), "1,234,567");
    }
}
