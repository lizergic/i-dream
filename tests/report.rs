//! Phase F integration tests for the static HTML report.
//!
//! The report is what users see when they run `i-dream open`. v1 is a
//! single self-contained HTML page (no JS, no remote assets). These
//! tests pin the contract so future template tweaks don't accidentally
//! reintroduce a CDN link, blow past the size budget, or drop a
//! required section.

use i_dream::report::{render, ObservationLine, ReportStats};

fn fixture_stats() -> ReportStats {
    ReportStats {
        last_consolidation: Some("2026-04-27T18:00:00Z".to_string()),
        total_cycles: 42,
        total_tokens_used: 123_456,
        last_activity: Some("2026-04-27T19:30:00Z".to_string()),
        output_tokens_5h: Some(1_500),
        output_tokens_7d: Some(45_000),
        recent_insights: vec![
            "Insight A: prefer matching against the failing test, not the implementation".into(),
            "Insight B: typing-clean code surfaces hidden invariants".into(),
        ],
        recent_observations: vec![
            ObservationLine {
                kind: "bugfix".into(),
                text: "Fixed race in worker".into(),
                created_at: "2026-04-20T10:15:00Z".into(),
            },
            ObservationLine {
                kind: "discovery".into(),
                text: "Discovered rate-limit: 100".into(),
                created_at: "2026-04-20T10:45:00Z".into(),
            },
        ],
        generated_at: "2026-04-27T20:00:00Z".to_string(),
    }
}

#[test]
fn report_starts_with_html5_doctype() {
    let html = render(&fixture_stats());
    assert!(
        html.starts_with("<!DOCTYPE html>") || html.starts_with("<!doctype html>"),
        "report must open with the HTML5 doctype, got: {}",
        &html[..html.len().min(80)]
    );
}

#[test]
fn report_includes_html_lang_attribute() {
    let html = render(&fixture_stats());
    assert!(
        html.contains("<html lang="),
        "report must declare a language for screen readers"
    );
}

#[test]
fn report_renders_total_cycle_count() {
    let html = render(&fixture_stats());
    assert!(
        html.contains("42"),
        "fixture cycle count `42` must appear in output"
    );
}

#[test]
fn report_renders_generated_at_timestamp() {
    let html = render(&fixture_stats());
    assert!(
        html.contains("2026-04-27T20:00:00Z"),
        "generated_at must appear so users know how stale the page is"
    );
}

#[test]
fn report_lists_each_recent_insight() {
    let html = render(&fixture_stats());
    for insight in &fixture_stats().recent_insights {
        assert!(
            html.contains(insight),
            "insight `{insight}` missing from report",
        );
    }
}

#[test]
fn report_lists_each_recent_observation() {
    let html = render(&fixture_stats());
    for obs in &fixture_stats().recent_observations {
        assert!(html.contains(&obs.text), "observation text missing");
        assert!(html.contains(&obs.kind), "observation kind missing");
    }
}

#[test]
fn report_has_no_network_references() {
    let html = render(&fixture_stats());
    // Spec D5 v1: no CDN, no remote fonts, no remote scripts.
    assert!(
        !html.contains("http://"),
        "report must not reference http:// resources"
    );
    assert!(
        !html.contains("https://"),
        "report must not reference https:// resources"
    );
    assert!(
        !html.contains("//cdn"),
        "report must not pull from a CDN"
    );
}

#[test]
fn report_is_deterministic_for_fixed_input() {
    // Two render calls with identical input must produce identical
    // output — otherwise the snapshot diff is unstable in CI.
    let a = render(&fixture_stats());
    let b = render(&fixture_stats());
    assert_eq!(a, b, "render must be a pure function of its input");
}

#[test]
fn report_handles_missing_optional_fields() {
    // No state file yet, no usage data, no observations — the report
    // should still render rather than panic on `unwrap` of `None`.
    let stats = ReportStats {
        last_consolidation: None,
        total_cycles: 0,
        total_tokens_used: 0,
        last_activity: None,
        output_tokens_5h: None,
        output_tokens_7d: None,
        recent_insights: vec![],
        recent_observations: vec![],
        generated_at: "2026-04-27T20:00:00Z".to_string(),
    };
    let html = render(&stats);
    assert!(html.contains("<!DOCTYPE html>") || html.contains("<!doctype html>"));
    assert!(html.contains("2026-04-27T20:00:00Z"));
}

#[test]
fn report_stays_under_size_budget_with_500_observations() {
    // Acceptance #4: report stays under 500 KB even with 500+ patterns.
    let mut stats = fixture_stats();
    stats.recent_observations = (0..500)
        .map(|i| ObservationLine {
            kind: format!("kind_{i}"),
            text: format!(
                "Observation #{i} — a moderately long description simulating real content"
            ),
            created_at: "2026-04-20T10:15:00Z".to_string(),
        })
        .collect();
    let html = render(&stats);
    assert!(
        html.len() < 500_000,
        "report grew to {} bytes — budget is 500 KB",
        html.len()
    );
}
