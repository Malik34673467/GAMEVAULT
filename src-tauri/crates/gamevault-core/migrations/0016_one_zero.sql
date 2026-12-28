-- 1.0.0

-- Mods: folders the user removed himself are not taken over again by the automatic search.
-- Paths and names are stored in lower case (Windows does not care about case).
CREATE TABLE mod_folder_ignored (
    game_id     INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    path        TEXT NOT NULL,
    PRIMARY KEY (game_id, path)
);

-- When a mod was seen for the first time ("Neu"). fresh = 0: was there at the first look.
CREATE TABLE mod_seen (
    game_id     INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    path        TEXT NOT NULL,
    name        TEXT NOT NULL,
    fresh       INTEGER NOT NULL DEFAULT 1 CHECK (fresh IN (0, 1)),
    seen_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (game_id, path, name)
);

-- Files that lie next to the game's own files. known = was there before, mod / game = the
-- user's answer to "Ist das eine Mod?" (mod also: recognised for certain),
-- replaced = a mod that overwrote a file of the game.
CREATE TABLE mod_files (
    game_id     INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    path        TEXT NOT NULL,
    name        TEXT NOT NULL,
    verdict     TEXT NOT NULL CHECK (verdict IN ('known', 'game', 'mod', 'replaced')),
    PRIMARY KEY (game_id, path, name)
);

-- Active mods per game (badge "Gemoddet").
CREATE TABLE mod_state (
    game_id     INTEGER PRIMARY KEY NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    active      INTEGER NOT NULL DEFAULT 0,
    total       INTEGER NOT NULL DEFAULT 0,
    checked_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

-- How long a game takes (entered by the user): main story, with extras, everything.
CREATE TABLE game_times (
    game_id        INTEGER PRIMARY KEY NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    main_minutes   INTEGER CHECK (main_minutes IS NULL OR main_minutes BETWEEN 1 AND 600000),
    extra_minutes  INTEGER CHECK (extra_minutes IS NULL OR extra_minutes BETWEEN 1 AND 600000),
    full_minutes   INTEGER CHECK (full_minutes IS NULL OR full_minutes BETWEEN 1 AND 600000),
    updated_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

-- Game series: only what the user changed himself. The rest is recognised by the title.
-- name = NULL: this game belongs to no series.
CREATE TABLE game_series (
    game_id     INTEGER PRIMARY KEY NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    name        TEXT,
    position    INTEGER
);

-- Milestones that were already celebrated (100 hours, finished, all achievements).
CREATE TABLE game_milestones (
    game_id     INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    kind        TEXT NOT NULL,
    reached_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    shown       INTEGER NOT NULL DEFAULT 0 CHECK (shown IN (0, 1)),
    PRIMARY KEY (game_id, kind)
);
-- What was reached before this version is not celebrated afterwards.
INSERT INTO game_milestones(game_id, kind, shown)
    SELECT id, 'hours100', 1 FROM games g
    WHERE MAX(
        COALESCE((SELECT SUM(s.duration_seconds) FROM game_sessions s WHERE s.game_id = g.id), 0),
        COALESCE((SELECT MAX(e.minutes) * 60 FROM external_playtime e WHERE e.game_id = g.id), 0)
    ) >= 360000;
INSERT INTO game_milestones(game_id, kind, shown)
    SELECT game_id, 'completed', 1 FROM game_personal WHERE completion_status = 'completed';
INSERT INTO game_milestones(game_id, kind, shown)
    SELECT game_id, 'perfect', 1 FROM achievements GROUP BY game_id HAVING SUM(unlocked = 0) = 0;
