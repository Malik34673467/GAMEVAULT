-- Phase 11: GAMEVAULT Guardian (file inventory, change detection, snapshots)
-- and Automation (rules TRIGGER -> CONDITION -> ACTION).

CREATE TABLE guardian_apps (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    name          TEXT NOT NULL CHECK (length(trim(name)) > 0),
    path          TEXT NOT NULL UNIQUE COLLATE NOCASE,
    game_id       INTEGER REFERENCES games(id) ON DELETE SET NULL,
    version       TEXT,
    created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    last_scan_at  TEXT,
    -- unknown | ok | changed | update | suspicious | missing
    state         TEXT NOT NULL DEFAULT 'unknown',
    files         INTEGER NOT NULL DEFAULT 0,
    bytes         INTEGER NOT NULL DEFAULT 0
);

-- Known-good state of each file (the "baseline").
CREATE TABLE guardian_files (
    app_id    INTEGER NOT NULL REFERENCES guardian_apps(id) ON DELETE CASCADE,
    rel_path  TEXT NOT NULL,
    size      INTEGER NOT NULL,
    mtime     INTEGER NOT NULL,
    sha256    TEXT,
    kind      TEXT NOT NULL,
    PRIMARY KEY (app_id, rel_path)
) WITHOUT ROWID;

-- Differences found by the last scan, waiting to be accepted as the new state.
CREATE TABLE guardian_pending (
    app_id    INTEGER NOT NULL REFERENCES guardian_apps(id) ON DELETE CASCADE,
    rel_path  TEXT NOT NULL,
    op        TEXT NOT NULL CHECK (op IN ('added', 'removed', 'changed')),
    size      INTEGER,
    mtime     INTEGER,
    sha256    TEXT,
    kind      TEXT,
    PRIMARY KEY (app_id, rel_path)
) WITHOUT ROWID;

CREATE TABLE guardian_events (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    app_id     INTEGER NOT NULL REFERENCES guardian_apps(id) ON DELETE CASCADE,
    at         TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    kind       TEXT NOT NULL,          -- baseline | quick | deep | accept | restore | repair
    verdict    TEXT NOT NULL,          -- ok | changed | update | suspicious | missing | info
    added      INTEGER NOT NULL DEFAULT 0,
    removed    INTEGER NOT NULL DEFAULT 0,
    changed    INTEGER NOT NULL DEFAULT 0,
    details    TEXT
);
CREATE INDEX ix_guardian_events_app ON guardian_events(app_id, at);

CREATE TABLE guardian_snapshots (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    app_id      INTEGER NOT NULL REFERENCES guardian_apps(id) ON DELETE CASCADE,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    label       TEXT,
    files       INTEGER NOT NULL,
    bytes       INTEGER NOT NULL,
    backed_up   INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE guardian_snapshot_files (
    snapshot_id  INTEGER NOT NULL REFERENCES guardian_snapshots(id) ON DELETE CASCADE,
    rel_path     TEXT NOT NULL,
    size         INTEGER NOT NULL,
    mtime        INTEGER NOT NULL,
    sha256       TEXT,
    backed_up    INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (snapshot_id, rel_path)
) WITHOUT ROWID;

CREATE TABLE automation_rules (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL CHECK (length(trim(name)) > 0),
    enabled     INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    rule        TEXT NOT NULL,         -- JSON: trigger, conditions, actions
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    last_run_at TEXT
);

CREATE TABLE automation_runs (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    rule_id   INTEGER REFERENCES automation_rules(id) ON DELETE SET NULL,
    rule_name TEXT NOT NULL,
    at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    trigger   TEXT NOT NULL,
    result    TEXT NOT NULL CHECK (result IN ('ok', 'skipped', 'failed', 'test')),
    message   TEXT
);
CREATE INDEX ix_automation_runs_at ON automation_runs(at);
