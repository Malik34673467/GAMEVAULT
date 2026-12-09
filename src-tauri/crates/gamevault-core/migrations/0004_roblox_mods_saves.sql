-- 0.5.0: Roblox as a platform, mod and save-game folders, Steam badges.

INSERT OR IGNORE INTO platforms (id, name, sort_order) VALUES ('roblox', 'Roblox', 8);

-- Artwork lookups that failed with the old CDN logic are tried again right away.
DELETE FROM provider_fetches WHERE what = 'artwork' AND ok = 0;
-- Achievements are synced again with the improved logic.
DELETE FROM provider_fetches WHERE what = 'achievements';

-- Folders that belong to a game: save games (backed up) and mods (managed).
CREATE TABLE game_folders (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id     INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    kind        TEXT NOT NULL CHECK (kind IN ('saves', 'mods')),
    path        TEXT NOT NULL CHECK (length(trim(path)) > 0),
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (game_id, kind, path)
);
CREATE INDEX ix_game_folders_game ON game_folders(game_id, kind);

-- Personal notes per mod (mods themselves are the files in the mod folder).
CREATE TABLE mod_notes (
    game_id     INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    notes       TEXT,
    PRIMARY KEY (game_id, name)
);

-- Steam profile: level, XP and badges (one row per badge).
CREATE TABLE steam_profile (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    level       INTEGER NOT NULL,
    xp          INTEGER NOT NULL,
    xp_to_next  INTEGER NOT NULL,
    xp_current_level INTEGER NOT NULL,
    updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE TABLE steam_badges (
    badge_id      INTEGER NOT NULL,
    app_id        TEXT NOT NULL DEFAULT '',
    level         INTEGER NOT NULL,
    xp            INTEGER NOT NULL,
    completed_at  TEXT,
    foil          INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (badge_id, app_id, foil)
);

-- Roblox: names of experiences (looked up online) and visits read from the player logs.
CREATE TABLE roblox_places (
    place_id       TEXT PRIMARY KEY NOT NULL,
    universe_id    TEXT,
    root_place_id  TEXT,
    name           TEXT,
    description    TEXT,
    creator        TEXT,
    fetched_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE TABLE roblox_visits (
    log_name    TEXT NOT NULL,
    place_id    TEXT NOT NULL,
    started_at  INTEGER NOT NULL,
    seconds     INTEGER NOT NULL CHECK (seconds >= 0),
    PRIMARY KEY (log_name, place_id, started_at)
);
