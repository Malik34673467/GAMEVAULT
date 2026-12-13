-- Phase 12: own download manager and GAMEVAULT REMOTE (Android companion).

CREATE TABLE downloads (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    url          TEXT NOT NULL,
    file_name    TEXT NOT NULL,
    target_dir   TEXT NOT NULL,
    -- queued | downloading | paused | done | failed | cancelled
    status       TEXT NOT NULL DEFAULT 'queued'
                 CHECK (status IN ('queued', 'downloading', 'paused', 'done', 'failed', 'cancelled')),
    total_bytes  INTEGER,
    done_bytes   INTEGER NOT NULL DEFAULT 0,
    error        TEXT,
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    finished_at  TEXT
);
CREATE INDEX ix_downloads_status ON downloads(status, id);

-- Paired phones. Only a hash of each device's secret is stored.
CREATE TABLE remote_devices (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    model        TEXT,
    token_hash   TEXT NOT NULL UNIQUE,
    permissions  TEXT NOT NULL DEFAULT '["view"]',
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    last_seen    TEXT,
    last_ip      TEXT
);

-- Programs a phone may start. Chosen on the PC only.
CREATE TABLE remote_programs (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL CHECK (length(trim(name)) > 0),
    path        TEXT NOT NULL UNIQUE COLLATE NOCASE,
    args        TEXT NOT NULL DEFAULT '[]',
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
