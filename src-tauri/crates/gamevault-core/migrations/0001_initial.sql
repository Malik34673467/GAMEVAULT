-- GAMEVAULT schema v1
-- Foundation tables for Phase 1 (settings) and Phase 2 (core library).
-- Later phases add their own tables through new migrations.

CREATE TABLE settings (
    key         TEXT PRIMARY KEY NOT NULL,
    value       TEXT NOT NULL,
    updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE platforms (
    id          TEXT PRIMARY KEY NOT NULL,
    name        TEXT NOT NULL,
    sort_order  INTEGER NOT NULL DEFAULT 0
);

INSERT INTO platforms (id, name, sort_order) VALUES
    ('steam',     'Steam',            1),
    ('epic',      'Epic Games',       2),
    ('ubisoft',   'Ubisoft Connect',  3),
    ('ea',        'EA App',           4),
    ('gog',       'GOG',              5),
    ('xbox',      'Xbox',             6),
    ('battlenet', 'Battle.net',       7),
    ('emulator',  'Emulator',         8),
    ('manual',    'Manual',           9);

CREATE TABLE games (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    title             TEXT NOT NULL CHECK (length(trim(title)) > 0),
    sort_title        TEXT NOT NULL,
    platform_id       TEXT NOT NULL REFERENCES platforms(id),
    platform_game_id  TEXT,
    description       TEXT,
    developer         TEXT,
    publisher         TEXT,
    release_date      TEXT,
    created_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE UNIQUE INDEX ux_games_platform_game ON games(platform_id, platform_game_id)
    WHERE platform_game_id IS NOT NULL;
CREATE INDEX ix_games_sort_title ON games(sort_title);
CREATE INDEX ix_games_created_at ON games(created_at);

-- Personal, user-owned values. Kept separate from imported metadata.
CREATE TABLE game_personal (
    game_id            INTEGER PRIMARY KEY NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    is_favorite        INTEGER NOT NULL DEFAULT 0 CHECK (is_favorite IN (0, 1)),
    rating             INTEGER CHECK (rating IS NULL OR rating BETWEEN 1 AND 10),
    notes              TEXT,
    completion_status  TEXT NOT NULL DEFAULT 'none'
        CHECK (completion_status IN ('none', 'backlog', 'playing', 'completed', 'abandoned')),
    tracking_enabled   INTEGER NOT NULL DEFAULT 1 CHECK (tracking_enabled IN (0, 1))
);
CREATE INDEX ix_game_personal_favorite ON game_personal(is_favorite);

CREATE TABLE installations (
    id                    INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id               INTEGER NOT NULL UNIQUE REFERENCES games(id) ON DELETE CASCADE,
    install_path          TEXT,
    executable_path       TEXT,
    executable_path_norm  TEXT,
    size_bytes            INTEGER,
    is_installed          INTEGER NOT NULL DEFAULT 1 CHECK (is_installed IN (0, 1)),
    updated_at            TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE UNIQUE INDEX ux_installations_exe ON installations(executable_path_norm)
    WHERE executable_path_norm IS NOT NULL;

CREATE TABLE launch_profiles (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id      INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    kind         TEXT NOT NULL CHECK (kind IN ('executable', 'uri', 'platform')),
    target       TEXT NOT NULL,
    arguments    TEXT,
    working_dir  TEXT,
    is_default   INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    sort_order   INTEGER NOT NULL DEFAULT 0,
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX ix_launch_profiles_game ON launch_profiles(game_id);

CREATE TABLE game_sessions (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id           INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    process_id        INTEGER,
    started_at        TEXT NOT NULL,
    ended_at          TEXT,
    duration_seconds  INTEGER CHECK (duration_seconds IS NULL OR duration_seconds >= 0),
    status            TEXT NOT NULL DEFAULT 'running'
        CHECK (status IN ('running', 'completed', 'recovered', 'corrected'))
);
CREATE INDEX ix_game_sessions_game_started ON game_sessions(game_id, started_at);
CREATE INDEX ix_game_sessions_started ON game_sessions(started_at);

CREATE TABLE genres (
    id    INTEGER PRIMARY KEY AUTOINCREMENT,
    name  TEXT NOT NULL UNIQUE COLLATE NOCASE
);
CREATE TABLE game_genres (
    game_id   INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    genre_id  INTEGER NOT NULL REFERENCES genres(id) ON DELETE CASCADE,
    PRIMARY KEY (game_id, genre_id)
);
CREATE INDEX ix_game_genres_genre ON game_genres(genre_id);

CREATE TABLE tags (
    id    INTEGER PRIMARY KEY AUTOINCREMENT,
    name  TEXT NOT NULL UNIQUE COLLATE NOCASE
);
CREATE TABLE game_tags (
    game_id  INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    tag_id   INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (game_id, tag_id)
);
CREATE INDEX ix_game_tags_tag ON game_tags(tag_id);

CREATE TABLE collections (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    name           TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(name)) > 0),
    sort_order     INTEGER NOT NULL DEFAULT 0,
    cover_game_id  INTEGER REFERENCES games(id) ON DELETE SET NULL,
    created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE TABLE collection_games (
    collection_id  INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    game_id        INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    added_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (collection_id, game_id)
);
CREATE INDEX ix_collection_games_game ON collection_games(game_id);

-- Artwork files. 'custom' = user-provided copy inside the app data folder,
-- 'provider' = cached download from a metadata provider (later phase).
CREATE TABLE artwork (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    game_id     INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    kind        TEXT NOT NULL CHECK (kind IN ('cover', 'background', 'banner', 'logo')),
    source      TEXT NOT NULL CHECK (source IN ('custom', 'provider')),
    file_path   TEXT NOT NULL,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (game_id, kind, source)
);

CREATE TABLE notifications (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    kind        TEXT NOT NULL,
    params      TEXT NOT NULL DEFAULT '{}',
    is_read     INTEGER NOT NULL DEFAULT 0 CHECK (is_read IN (0, 1)),
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX ix_notifications_created ON notifications(created_at);

CREATE TABLE integration_states (
    platform_id   TEXT PRIMARY KEY NOT NULL REFERENCES platforms(id) ON DELETE CASCADE,
    enabled       INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    last_scan_at  TEXT,
    status        TEXT,
    details       TEXT
);
