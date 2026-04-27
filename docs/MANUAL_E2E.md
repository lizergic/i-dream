# Manual end-to-end test — i-dream Windows port + claude-mem federation

This script is the human-on-real-hardware verification gate for PR-B.
The CI matrix in `.github/workflows/ci.yml` proves the binary builds
and the unit + integration suites pass on three OS images. This script
proves the **integration with Claude Code itself** works on a real
user's machine — daemon → hook ingress → consolidation cycle → digest
→ claude-mem visibility.

Run on:

  1. A clean Windows 10/11 VM or workstation.
  2. A clean macOS 13+ machine.

Linux is best-effort per spec D2 — verify if you have a systemd box
handy, but it's not a release-blocker for this PR.

Each step lists the **exact command** and the **expected outcome**.
Anything not matching is a P0 finding that should be filed before merge.

---

## 0 — Prereqs (each platform)

  - [ ] Recent Claude Code installed (`claude --version` succeeds)
  - [ ] `~/.claude/projects/` exists and contains at least one
        transcript .jsonl from a prior CC session (so the fallback
        path has data to surface)
  - [ ] No prior `i-dream` install — if there is one, run
        `i-dream install --hooks-only --print-only > /tmp/before.txt`
        and save it for the backward-compat check in step 6.
  - [ ] **Optional** but recommended: `claude-mem` installed with the
        `subconscious-digest-reader` branch from the federation
        cousin PR. Without it the report will fall back to transcript
        scanning, which is the documented degraded path.

---

## 1 — Build + install i-dream

  - [ ] **Windows:** install Rust via `rustup.exe` (default MSVC
        toolchain), then:
        ```
        cd path\to\i-dream
        cargo build --release
        ```
        Expected: clean build, `target\release\i-dream.exe` ~5–10 MB.

  - [ ] **macOS:** install Rust via `rustup` (default toolchain), then:
        ```
        cd path/to/i-dream
        cargo build --release
        ```

  - [ ] **Both:** copy the binary somewhere stable on PATH:
        Windows → `C:\Tools\i-dream.exe` (and add to PATH)
        macOS  → `/usr/local/bin/i-dream`

  - [ ] Run `i-dream install --print-only` and visually verify:
        - Four hook command lines (`signal session_start --stdin`,
          `signal post_tool_use --stdin`,
          `signal user_prompt_submit --stdin --analyze-sentiment`,
          `signal stop --stdin`)
        - Platform autostart artifact body (Task XML on Windows,
          plist on macOS, systemd unit on Linux)

---

## 2 — `i-dream install` (the real run)

  - [ ] `i-dream install` (no flags). Expected:
        - On macOS: `launchctl list | grep i-dream` shows
          `com.i-dream.daemon` registered; PID is non-zero (daemon
          autostarts).
        - On Windows: `schtasks /Query /TN i-dream` shows the task
          `Ready` (or `Running` if it autostarted on logon — the
          task fires at next logon, not at install).
        - `~/.claude/settings.json` has `hooks.SessionStart`,
          `hooks.PostToolUse`, `hooks.UserPromptSubmit`, and
          `hooks.Stop` populated with command strings pointing at
          your i-dream binary.

  - [ ] Run `i-dream install` **a second time**. Expected: no
        duplicate hooks in `settings.json`, no second task in
        Task Scheduler / second LaunchAgent — confirms idempotence.

---

## 3 — Daemon liveness

  - [ ] **macOS:** `i-dream status`. Expected: `Daemon: running
        (PID <n>)`.
  - [ ] **Windows:** Either `i-dream status` (PID-file presence) or
        Task Manager → Details, look for `i-dream.exe`.

  - [ ] Confirm the touch-file signal directory exists and is empty:
        ```
        ls ~/.claude/subconscious/signals/
        ```

---

## 4 — Hook ingress (the cross-platform pipe)

  - [ ] Open Claude Code: `claude` from any project directory. Send a
        single normal prompt — anything benign like "list the files
        here".

  - [ ] **Within ~1 second** of the prompt completing, check
        `~/.claude/subconscious/logs/events.jsonl`. Expected:
        - At least one `session_start` event
        - At least one `tool_use` event per tool the assistant ran
        - One `user_signal` event for the prompt with sentiment fields
          (`uppercase_words`, `swear_count`, `correction`,
          `positive`, `frustration_score`) populated

  - [ ] Send a frustrated prompt: `NO that's WRONG, undo this`.
        Expected: a new `user_signal` line with `correction: true`,
        `uppercase_words >= 2`, `frustration_score > 0`.

  - [ ] Send a positive prompt: `perfect, exactly what I needed`.
        Expected: `positive: true`.

---

## 5 — Consolidation cycle + report

  - [ ] Idle the system for the configured threshold (default
        ~10 minutes). Or trigger manually:
        ```
        i-dream dream all
        ```

  - [ ] After the cycle completes, verify:
        - `~/.claude/subconscious/state.json` has
          `total_cycles >= 1`, `last_consolidation` set to a recent
          ISO timestamp.
        - `~/.claude/subconscious/dreams/insights.md` exists and has
          at least a header.
        - `~/.claude/subconscious/report.html` was rewritten — its
          mtime is within the last minute.

  - [ ] `i-dream open`. Expected: default browser opens the report.
        Visually confirm:
        - "Total cycles" non-zero
        - "Last consolidation" matches state.json
        - Recent observations list shows entries from claude-mem
          (if installed) or from transcript files (fallback)
        - Page weight under 500 KB even after multiple cycles
        - `view-source:` shows no `http://` / `https://` / `//cdn`
          references

---

## 6 — Federation handshake (claude-mem present)

Skip if claude-mem isn't installed; flag this run as "fallback-only."

  - [ ] In claude-mem's settings, enable
        `CLAUDE_MEM_SUBCONSCIOUS_DIGEST = true`.

  - [ ] Open Claude Code. The SessionStart context should contain a
        block beginning with `# i-dream subconscious digest` (or the
        agreed marker — see the federation spec §6.1). The block
        comes from claude-mem reading `~/.claude/subconscious/digest.json`.

  - [ ] Open the report (`i-dream open`). The "Recent observations"
        section should show items pulled from `claude-mem.db`'s
        `v_observations` view, not the transcript fallback.

---

## 7 — Backward compat (upgrade from a Unix-socket install)

Only relevant on macOS / Linux where users may have a pre-Phase-E.5
install with bash hook scripts.

  - [ ] Restore the saved `before.txt` from step 0 OR manually craft
        a settings.json with a legacy entry:
        ```
        { "type": "command",
          "command": "bash ~/.claude/subconscious/hooks/session-start.sh" }
        ```

  - [ ] Run `i-dream install`. Expected: legacy entry is replaced (or
        appended to without duplicate); `i-dream hooks status` reports
        all four events as installed.

---

## 8 — Uninstall

  - [ ] `i-dream hooks uninstall` then `i-dream install --autostart-only --print-only`
        — verify the would-be unregister command is not run, and
        settings.json no longer has i-dream-pointing hook commands.
  - [ ] **macOS:** manually `launchctl bootout gui/<uid>
        ~/Library/LaunchAgents/com.i-dream.daemon.plist` and remove the
        plist. Expected: daemon stops on next reboot; no LaunchAgent
        on `launchctl list`.
  - [ ] **Windows:** `schtasks /Delete /TN i-dream /F`. Expected: task
        no longer appears in Task Scheduler.

---

## 9 — Console flash check (Windows only)

Spec §6.2 requires no console flash on daemon start.

  - [ ] At next logon, observe whether a `cmd.exe` window flashes
        when the daemon launches. Expected: no flash.

  - [ ] **Known issue:** until the CLI/daemon-binary split lands
        (Phase A Task A7, deferred), the daemon shares its entry
        point with interactive subcommands. The
        `#![windows_subsystem = "windows"]` attribute that would
        suppress the console can't be applied without breaking
        `i-dream status` / `config` / `inspect` interactive output.
        File the flash as a P1 follow-up rather than a blocker.

---

## 10 — Sign-off

  - [ ] Windows results: PASS / FAIL with notes
  - [ ] macOS results: PASS / FAIL with notes
  - [ ] Linux (optional): PASS / FAIL with notes
  - [ ] Any P0 findings filed in tracker
  - [ ] PR description updated with the test-run summary

If all three platforms PASS through step 8, the PR is ready for
upstream review.
