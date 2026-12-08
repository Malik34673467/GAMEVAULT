-- GAMEVAULT schema v3: more platforms, launcher playtime, achievements,
-- personal challenges and the media gallery.

-- Playtime a launcher reports (e.g. Steam). Kept apart from GAMEVAULT's own
-- sessions so nothing is counted twice and both sources stay visible.
CREATE TABLE external_playtime (
    game_id         INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    source          TEXT NOT NULL,
    minutes         INTEGER NOT NULL DEFAULT 0 CHECK (minutes >= 0),
    last_played_at  TEXT,
    updated_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (game_id, source)
);

-- Remembers online lookups so they are not repeated on every start.
CREATE TABLE provider_fetches (
    game_id       INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    what          TEXT NOT NULL CHECK (what IN ('artwork', 'metadata', 'achievements')),
    attempted_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    ok            INTEGER NOT NULL CHECK (ok IN (0, 1)),
    PRIMARY KEY (game_id, what)
);

-- Official platform achievements (read from the platform, never edited).
CREATE TABLE achievements (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id          INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    api_name         TEXT NOT NULL,
    title            TEXT NOT NULL,
    description      TEXT,
    icon_url         TEXT,
    icon_locked_url  TEXT,
    hidden           INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1)),
    unlocked         INTEGER NOT NULL DEFAULT 0 CHECK (unlocked IN (0, 1)),
    unlocked_at      TEXT,
    rarity_percent   REAL,
    updated_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (game_id, api_name)
);
CREATE INDEX ix_achievements_unlocked ON achievements(unlocked, unlocked_at);

-- Personal challenges – separate from official achievements.
CREATE TABLE challenges (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id         INTEGER REFERENCES games(id) ON DELETE CASCADE,
    title           TEXT NOT NULL CHECK (length(trim(title)) > 0),
    kind            TEXT NOT NULL CHECK (kind IN ('complete', 'playtime', 'custom')),
    target_minutes  INTEGER CHECK (target_minutes IS NULL OR target_minutes > 0),
    notes           TEXT,
    completed_at    TEXT,
    created_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX ix_challenges_game ON challenges(game_id);

-- Screenshots and videos. GAMEVAULT only references the files – it never
-- moves or deletes originals.
CREATE TABLE media (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    path              TEXT NOT NULL,
    path_norm         TEXT NOT NULL UNIQUE,
    kind              TEXT NOT NULL CHECK (kind IN ('image', 'video')),
    game_id           INTEGER REFERENCES games(id) ON DELETE SET NULL,
    game_set_by_user  INTEGER NOT NULL DEFAULT 0 CHECK (game_set_by_user IN (0, 1)),
    source            TEXT NOT NULL CHECK (source IN ('scan', 'import')),
    description       TEXT,
    is_favorite       INTEGER NOT NULL DEFAULT 0 CHECK (is_favorite IN (0, 1)),
    size_bytes        INTEGER,
    taken_at          TEXT NOT NULL,
    missing           INTEGER NOT NULL DEFAULT 0 CHECK (missing IN (0, 1)),
    added_at          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX ix_media_game ON media(game_id);
CREATE INDEX ix_media_taken ON media(taken_at);

CREATE TABLE media_tags (
    media_id  INTEGER NOT NULL REFERENCES media(id) ON DELETE CASCADE,
    tag       TEXT NOT NULL COLLATE NOCASE,
    PRIMARY KEY (media_id, tag)
);
