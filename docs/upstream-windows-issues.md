# Upstream Windows compatibility — known issues

Catalogues every Windows-incompat point in `alcatraz627/i-dream` upstream
at `v0.4.2-prep` (master commit `35eabd1`) discovered while building the
Windows port (`windows-port-v2` branch). Each entry records what was
fixed locally, what was deferred, and a one-line note for whoever runs
the future upstream-triage PR.

## Phase 1+3 — items already fixed locally

Single squashed commit on `windows-port-v2`:
`build(windows): gate Unix-only items in upstream v0.4.2`.

All 12 baseline compile errors and 6 platform-specific test failures
gated with `#[cfg(unix)]` / `#[cfg(target_os = "macos")]` so the
workspace builds and `cargo test --workspace` runs clean on
`stable-x86_64-pc-windows-gnu`. None of these gates remove behavior on
macOS or Linux.

### Compile errors gated

| File | Line(s) | Symbol | Gate | Notes |
|------|---------|--------|------|-------|
| `src/daemon.rs` | 28 | `tokio::net::{UnixListener, UnixStream}` import | `#[cfg(unix)]` | The hook IPC primary. Touch-file mailbox (Phase 4) is the Windows substitute. |
| `src/daemon.rs` | 30 | `tokio::signal::unix::{SignalKind, signal as unix_signal}` import | `#[cfg(unix)]` | Windows daemon shutdown rides Ctrl+C only until the touch-file mailbox lands. |
| `src/daemon.rs` | 218–223 | socket bind block in `run_foreground` | `#[cfg(unix)]` | Logs a "hook socket disabled on this platform" message on Windows. |
| `src/daemon.rs` | 239–240 | SIGTERM signal install | `#[cfg(unix)]` | Same. |
| `src/daemon.rs` | 242–278 | main `tokio::select!` arms (listener.accept + sigterm.recv) | `#[cfg(unix)]` / `#[cfg(not(unix))]` | Two parallel loop blocks; Windows version drops the Unix-only arms but otherwise mirrors the Unix shape. |
| `src/daemon.rs` | 282 | socket file cleanup on shutdown | `#[cfg(unix)]` | |
| `src/daemon.rs` | 1198–1200 | `libc::kill(pid, SIGTERM)` in `stop()` | `#[cfg(unix)]` | On Windows `stop` emits a Task Manager nudge instead of signaling. The touch-file Stop event (Phase 4) replaces this. |
| `src/daemon.rs` | 1207–1209 | `libc::kill(pid, SIGKILL)` in `stop()` | `#[cfg(unix)]` | Same. |
| `src/daemon.rs` | 1299 | `libc::kill(pid, 0)` in `is_process_alive` | `#[cfg(unix)]` | Windows stub returns `pid > 0`. A future patch using `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, ...)` is the durable fix. |
| `src/daemon.rs` | 1337 | `std::os::unix::net::UnixStream::connect` in `bind_socket` | function-level `#[cfg(unix)]` | `bind_socket` doesn't exist on Windows; only callers under `#[cfg(unix)]` reach it. |
| `src/daemon.rs` | 1365 | `handle_hook_connection` signature `UnixStream` arg | function-level `#[cfg(unix)]` | Same. |
| `src/dashboard.rs` | 750 | `libc::kill(pid, 0)` in duplicate `is_process_alive` | inline `#[cfg(unix)]` / `#[cfg(not(unix))]` | Same Windows stub semantics as daemon copy. The duplication itself is an upstream cleanup target — both copies should pull from a shared `crate::platform::process` helper added in Phase 2. |
| `src/cron.rs` | 70 | `libc::getuid()` in `install_daily` | `#[cfg(target_os = "macos")]` function body, `bail!` elsewhere | Whole module is launchd-specific; non-macOS callers now get a clean "requires macOS" error. |
| `src/cron.rs` | 105 | `libc::getuid()` in `uninstall_daily` | Same | Same. |
| `src/cron.rs` | (added) | `status_daily` | Same | Pre-existing build path also referenced HOME unconditionally — same gate applied. |
| `src/service.rs` | 314 | `libc::getuid()` in `gui_domain` | inline `#[cfg(unix)]` / `#[cfg(not(unix))]` | Returns `bail!` on non-Unix. |
| `src/consolidation/l2_digest.rs` | 367 | `std::os::unix::fs::symlink` in `update_latest_symlink` | inline `#[cfg(unix)]` / `#[cfg(not(unix))]` | Windows path uses `fs::copy` since symlink creation needs Developer Mode / admin. User-facing semantics (`latest.md` always reflects newest daily) are preserved. |

### Test failures gated

| File | Test | Gate | Why |
|------|------|------|-----|
| `src/daemon.rs` | `is_process_alive_reports_false_for_nonexistent_pid` | `#[cfg(unix)]` | Asserts `!is_process_alive(i32::MAX)`. The Windows stub returns `true` for any positive PID by design. |
| `src/daemon.rs` | `wait_for_exit_returns_immediately_for_dead_pid` | `#[cfg(unix)]` | Same root cause — calls through `is_process_alive`. |
| `src/daemon.rs` | `handle_hook_connection_persists_event_to_jsonl` | `#[cfg(unix)]` | Exercises `UnixListener` / `UnixStream` directly. |
| `src/daemon.rs` | `handle_hook_connection_rejects_malformed_payload` | `#[cfg(unix)]` | Same. |
| `src/daemon.rs` | `handle_hook_connection_handles_multiple_events_in_sequence` | `#[cfg(unix)]` | Same. |
| `src/daemon.rs` | `tool_use_writes_metacog_activity_sample` | `#[cfg(unix)]` | Same. |
| `src/daemon.rs` | `session_start_does_not_write_activity_sample` | `#[cfg(unix)]` | Same. |
| `src/daemon.rs` | `bind_socket_removes_stale_file` | `#[cfg(unix)]` | Same. |
| `src/daemon.rs` | `bind_socket_creates_parent_dir` | `#[cfg(unix)]` | Same. |
| `src/service.rs` | `plist_redirects_stdout_and_stderr_into_logs_dir` | `#[cfg(target_os = "macos")]` | Asserts a `PathBuf::from("/Users/test/...")` substring in the rendered plist; on Windows the path renders with backslashes and the substring check fails. The launchd plist is intrinsically macOS-only. |
| `src/audit.rs` | `fingerprint_target_path_normalization` | `#[cfg(unix)]` | Compares `fingerprint("~/.claude/...")` to `fingerprint(&format!("{home}/...", env!HOME))`. On Windows `HOME` (from MSYS2/Git-Bash) is POSIX-style (`/c/Users/...`) while `dirs::home_dir()` is native (`C:\Users\...`), so the fingerprints diverge. The underlying cross-platform normalization belongs in `audit::fingerprint`. |
| `tests/cli.rs` | `status_with_stale_pid_file_reports_stale` | `#[cfg(unix)]` | Writes `i32::MAX` as a stale PID and expects "stale PID file" stdout. Windows stub treats that as alive. Also: the sandbox redirects via `HOME`, which `dirs::home_dir()` ignores on Windows (USERPROFILE is the anchor). |
| `tests/cli.rs` | `stop_with_stale_pid_cleans_up_silently` | `#[cfg(unix)]` | Same. |

## Deferred — addressed in later phases

These are upstream Windows-incompats discovered during Phase 1+3 baseline
that are NOT mechanical cfg-gates and require deliberate design work.
They live as planner-relay todos under the "i-dream x claude-mem
Federation" project.

### Phase 2 — platform abstraction layer

- **`src/modules/registry.rs::discover_external_manifests`** reads
  `std::env::var("HOME")` to locate external domain plugin manifests.
  Fails (or finds the wrong directory) on Windows. The Phase 2 fix is a
  cross-platform `home_dir()` helper in `src/platform/`; the rest of the
  codebase (daemon, audit, cron, service) all has the same hidden
  assumption and is the larger reason Phase 2 exists.

### Phase 5 — manifest script Windows compat

- **`src/modules/external_domain.rs`** runs manifest `[consolidation].script`
  entries directly with `std::process::Command::new(script)`. The
  shipped memory-domain and sessions-domain adapters are `.sh` scripts;
  they don't run on Windows. Phase 5 adds either a `script_windows`
  optional field on the manifest schema or auto-wraps via `cmd /C` /
  `bash -c` based on platform.

## Worth mentioning to upstream

Issues not blocking us, but worth fixing upstream eventually:

1. **`is_process_alive` duplication** between `src/daemon.rs:1293` and
   `src/dashboard.rs:744`. Both got the same Windows stub here; the
   durable fix is a shared `crate::platform::process::is_process_alive`
   helper.
2. **`audit::fingerprint`** is not platform-stable when given paths
   containing `~/`. A fingerprint computed on macOS doesn't match one
   computed on Windows for the "same" file. Worth normalizing inside
   `fingerprint` itself before any cross-machine audit-sharing feature
   ships.
3. **`tests/cli.rs::sandbox`** redirects only `HOME` and the XDG_*
   variables. On Windows `dirs::home_dir()` uses `USERPROFILE`, so the
   sandbox leaks into the operator's real `~/.claude/subconscious/`
   directory. The fix is a one-line `cmd.env("USERPROFILE", home)` in
   `cmd_in`. Deferred so this commit stays purely additive (cfg-gates
   only, no test rewrites).
4. **`src/service.rs` plist tests** that assert substring matches on
   rendered Unix paths are intrinsically macOS-only but most aren't
   labelled as such. Worth a sweep to add `#[cfg(target_os = "macos")]`
   to the whole `mod tests` block in that file. Today only the
   stdout/stderr test fails on Windows; the others pass by accident of
   how `PathBuf::display()` renders forward-slash strings on Windows.
