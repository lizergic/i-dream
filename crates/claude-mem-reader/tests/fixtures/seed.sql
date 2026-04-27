-- Minimal claude-mem-compatible schema + federation views.
-- Mirrors the contract from claude-mem's `createSubconsciousFederationViews`
-- migration (schema version 28 in the upstream MigrationRunner).

CREATE TABLE sdk_sessions (
  id INTEGER PRIMARY KEY,
  memory_session_id TEXT UNIQUE NOT NULL,
  project TEXT NOT NULL,
  started_at TEXT NOT NULL,
  completed_at TEXT,
  status TEXT NOT NULL DEFAULT 'active'
);

CREATE TABLE observations (
  id INTEGER PRIMARY KEY,
  memory_session_id TEXT NOT NULL,
  project TEXT NOT NULL,
  text TEXT,
  type TEXT NOT NULL,
  created_at TEXT NOT NULL,
  created_at_epoch INTEGER NOT NULL
);

CREATE TABLE session_summaries (
  id INTEGER PRIMARY KEY,
  memory_session_id TEXT NOT NULL,
  project TEXT NOT NULL,
  request TEXT, investigated TEXT, learned TEXT, completed TEXT, next_steps TEXT,
  created_at TEXT NOT NULL,
  created_at_epoch INTEGER NOT NULL
);

CREATE VIEW v_observations AS
  SELECT id, memory_session_id AS session_id, type AS kind, text, created_at, NULL AS tool_name
  FROM observations;

CREATE VIEW v_sessions AS
  SELECT memory_session_id AS id, started_at, completed_at AS ended_at, project AS cwd, NULL AS model
  FROM sdk_sessions;

CREATE VIEW v_summaries AS
  SELECT memory_session_id AS session_id,
         COALESCE(request, '') || char(10) || COALESCE(investigated, '') AS content,
         created_at
  FROM session_summaries;

-- Seed data: one session, three observations, one summary.
INSERT INTO sdk_sessions (memory_session_id, project, started_at, completed_at, status)
  VALUES ('s-001', '/work/foo', '2026-04-20T10:00:00Z', '2026-04-20T11:00:00Z', 'completed');

INSERT INTO observations (memory_session_id, project, text, type, created_at, created_at_epoch) VALUES
  ('s-001', '/work/foo', 'Fixed race in worker',       'bugfix',    '2026-04-20T10:15:00Z', 1745146500),
  ('s-001', '/work/foo', 'Extracted retry helper',     'refactor',  '2026-04-20T10:30:00Z', 1745147400),
  ('s-001', '/work/foo', 'Discovered rate-limit: 100', 'discovery', '2026-04-20T10:45:00Z', 1745148300);

INSERT INTO session_summaries
  (memory_session_id, project, request, investigated, learned, completed, next_steps, created_at, created_at_epoch)
  VALUES ('s-001', '/work/foo', 'fix flaky test', 'worker timing',
          'race on shared state', 'added mutex', 'add stress test',
          '2026-04-20T11:00:00Z', 1745149200);
