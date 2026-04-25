//! Failing test for the cross-platform path abstraction (Phase A Task A2).
//!
//! Asserts that `i_dream::platform::paths::*` resolves home, subconscious,
//! signal, report, and claude-mem-db paths consistently. The test exists
//! to compile-fail until Task A3 lands the module.
//!
//! See M:/Github/i-dream-windows/docs/plans/2026-04-22-i-dream-windows-federation-plan.md
//! Task A2 (this file) and Task A3 (the implementation it drives).

use std::path::PathBuf;

#[test]
fn home_dir_resolves() {
    let home = i_dream::platform::paths::home_dir();
    assert!(home.is_absolute());
    assert!(home.exists(), "home dir should exist on a normal system");
}

#[test]
fn subconscious_dir_is_under_home() {
    let home = i_dream::platform::paths::home_dir();
    let sub = i_dream::platform::paths::subconscious_dir();
    assert!(sub.starts_with(&home));
    assert!(sub.ends_with(PathBuf::from(".claude").join("subconscious")));
}

#[test]
fn claude_mem_db_path_is_conventional() {
    let p = i_dream::platform::paths::claude_mem_db();
    assert!(p.ends_with(PathBuf::from(".claude-mem").join("claude-mem.db")));
}

#[test]
fn signal_dir_under_subconscious() {
    let s = i_dream::platform::paths::signal_dir();
    assert!(s.ends_with(PathBuf::from("subconscious").join("signals")));
}

#[test]
fn report_path_under_subconscious() {
    let r = i_dream::platform::paths::report_html();
    assert!(r.ends_with(PathBuf::from("subconscious").join("report.html")));
}
