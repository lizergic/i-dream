//! Integration test for the cross-platform path abstraction (Phase 2).
//!
//! Asserts that `i_dream::platform::paths::*` resolves home, subconscious,
//! signal, report, and claude-mem-db paths consistently. Tests live under
//! `tests/` (an integration test surface) so they exercise the `i-dream`
//! lib crate the same way external code would.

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
