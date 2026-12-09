-- 0.5.2: launchers that were imported like games (e.g. "Battle.net") are removed,
-- and DLCs per game are stored.
DELETE FROM games
 WHERE platform_id IN ('battlenet', 'ea', 'ubisoft', 'epic', 'gog')
   AND lower(trim(title)) IN ('battle.net', 'blizzard battle.net', 'ea app', 'ea', 'origin',
                              'ubisoft connect', 'uplay', 'epic games launcher', 'gog galaxy');

CREATE TABLE dlcs (
    game_id      INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    external_id  TEXT NOT NULL,
    title        TEXT NOT NULL,
    -- 1 = owned, 0 = not owned, NULL = unknown
    owned        INTEGER,
    installed    INTEGER NOT NULL DEFAULT 0,
    store_url    TEXT,
    updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (game_id, external_id)
);
