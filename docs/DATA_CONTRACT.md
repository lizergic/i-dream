# Data contract — i-dream × claude-mem federation

**Version:** 1 (PR-B in the federation spec)
**Spec source of truth:**
[`2026-04-22-claude-mem-idream-federation-design.md`](https://github.com/lizergic/i-dream-windows/blob/main/docs/specs/2026-04-22-claude-mem-idream-federation-design.md)
§7 — this file mirrors the on-the-wire pieces only, versioned alongside
the i-dream binary so the contract can't drift silently from what
ships.

There are two surfaces. **The SQLite views** are how i-dream *reads*
claude-mem's data when both tools are installed. **`digest.json`** is
how i-dream *writes* the per-cycle digest that claude-mem injects into
SessionStart.

---

## 1. SQLite read views (claude-mem → i-dream)

claude-mem's migration `createSubconsciousFederationViews` (schema
version 28) creates three SQL views. i-dream opens
`~/.claude-mem/claude-mem.db` with `mode=ro` via the `claude-mem-reader`
crate's [`ClaudeMemReader`](../crates/claude-mem-reader/src/reader.rs)
and queries these views — never the underlying tables.

### `v_observations`

```sql
CREATE VIEW v_observations AS
  SELECT
    id,                              -- INTEGER, observations.id
    memory_session_id AS session_id, -- TEXT
    type AS kind,                    -- TEXT (e.g. "bugfix", "discovery")
    text,                            -- TEXT (may be NULL on legacy rows)
    created_at,                      -- TEXT, ISO-8601
    NULL AS tool_name                -- placeholder for later
  FROM observations;
```

i-dream's view contract:

| Column        | Stability    | Notes                                       |
|---------------|--------------|---------------------------------------------|
| `id`          | stable       | Primary key, monotonic.                     |
| `session_id`  | stable       | UUID-like text, joins to `v_sessions.id`.   |
| `kind`        | stable       | Free-form text; i-dream treats as a label.  |
| `text`        | stable       | NULL → empty string in the reader.          |
| `created_at`  | stable       | ISO-8601 with `Z` suffix.                   |
| `tool_name`   | reserved     | Always NULL today; reserved for future.     |

The reader joins back to `observations` for `created_at_epoch` to
filter `observations_since(SystemTime)` server-side. A future
contract bump will add an indexed epoch column to the view itself
and let the reader drop the join.

### `v_sessions`

```sql
CREATE VIEW v_sessions AS
  SELECT
    memory_session_id AS id,         -- TEXT, joins to v_observations.session_id
    started_at,                      -- TEXT, ISO-8601
    completed_at AS ended_at,        -- TEXT, ISO-8601, NULL if still active
    project AS cwd,                  -- TEXT, the cwd at session start
    NULL AS model                    -- placeholder
  FROM sdk_sessions;
```

| Column       | Stability    | Notes                                       |
|--------------|--------------|---------------------------------------------|
| `id`         | stable       | UUID-like text.                             |
| `started_at` | stable       | ISO-8601 with `Z`.                          |
| `ended_at`   | stable       | NULL while session is active.               |
| `cwd`        | stable       | Working directory recorded by claude-mem.   |
| `model`      | reserved     | NULL today; reserved.                       |

### `v_summaries`

```sql
CREATE VIEW v_summaries AS
  SELECT
    memory_session_id AS session_id,
    COALESCE(request, '') || char(10) || COALESCE(investigated, '') AS content,
    created_at
  FROM session_summaries;
```

i-dream treats `content` as opaque markdown-ish text. claude-mem may
expand the SQL expression in future migrations to include `learned`
and `next_steps`; readers must not assume a specific column count
inside `content`.

---

## 2. `digest.json` (i-dream → claude-mem)

Written by the i-dream daemon at the end of every consolidation cycle
to:

```
~/.claude/subconscious/digest.json
```

claude-mem's SessionStart context-builder reads this file when the
`CLAUDE_MEM_SUBCONSCIOUS_DIGEST` setting is `true`. It's a single JSON
object; missing optional fields are treated as "no signal in that
slot."

```jsonc
{
  "version": 1,
  "generated_at": "2026-04-27T18:00:00Z", // ISO-8601, UTC

  "cycle": {
    "id": "2026-04-27T18:00:00Z",         // ISO-8601, doubles as ID
    "ran_at": "2026-04-27T18:00:00Z",
    "tokens_used": 1234
  },

  "insights": [                            // 0..N short headlines
    "Prefer matching against the failing test, not the implementation",
    "Typing-clean code surfaces hidden invariants"
  ],

  "intuitions": [                          // 0..N feel-checks
    {
      "headline": "This refactor smells like the calibration regression we hit last week",
      "confidence": 0.74
    }
  ],

  "intentions": [                          // 0..N pending reminders
    {
      "id": "intent-2026-04-25-002",
      "summary": "Re-run the perf bench after the cache-invalidation PR lands",
      "trigger": "next session in /work/foo"
    }
  ]
}
```

Stability rules:

- The `version` field is the schema version. Breaking changes bump it
  and ship a new migration in claude-mem.
- Unknown top-level keys MUST be ignored by claude-mem (forwards compat).
- Missing optional sections (`intuitions`, `intentions`) → empty arrays.
- `confidence` is `[0, 1]`.
- Field names use `snake_case` to match the rest of the i-dream surface.

---

## 3. Compatibility matrix

| i-dream | claude-mem migration | Behavior                                  |
|---------|----------------------|-------------------------------------------|
| < PR-B  | < 28                 | No federation; i-dream falls back to scanning `~/.claude/projects/*/transcript.jsonl`. |
| ≥ PR-B  | < 28                 | i-dream's reader sees no views, falls back to transcript scan. |
| < PR-B  | ≥ 28                 | claude-mem has the views but no client; harmless. |
| ≥ PR-B  | ≥ 28                 | Full federation. Both halves visible.     |

---

## 4. What's NOT in the contract

These belong to the implementation and may change without a contract bump:

- The exact directory structure under `~/.claude/subconscious/` other
  than `digest.json` and `report.html`.
- The body of `report.html` — it's a human-facing artifact, not a
  parser-facing one.
- Any specific module's internal JSON files (`dreams/patterns.json`,
  `metacog/activity.jsonl`, etc.). These are i-dream-internal.
- The hook-script command lines registered in `~/.claude/settings.json`
  — those evolve with the i-dream binary's CLI surface. Users opting
  out of `i-dream install` are responsible for keeping their own
  registration in sync.
