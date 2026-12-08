-- GAMEVAULT schema v2: playtime tracking and Steam integration.

-- Heartbeat of a running session; used to close sessions safely after a crash.
ALTER TABLE game_sessions ADD COLUMN last_seen_at TEXT;
CREATE INDEX ix_game_sessions_status ON game_sessions(status);

-- Manual process name -> game mapping for games whose process lives elsewhere.
CREATE TABLE process_mappings (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id       INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    process_name  TEXT NOT NULL,
    created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (game_id, process_name)
);
CREATE INDEX ix_process_mappings_name ON process_mappings(process_name);

CREATE INDEX ix_installations_installed ON installations(is_installed);
