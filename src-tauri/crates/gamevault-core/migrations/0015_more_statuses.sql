-- More game statuses: "unfinished" (noch nicht abgeschlossen) and "endless"
-- (abschließen nicht möglich). SQLite cannot change a CHECK constraint, so the small
-- table is rebuilt; every value is copied over unchanged.
CREATE TABLE game_personal_new (
    game_id            INTEGER PRIMARY KEY NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    is_favorite        INTEGER NOT NULL DEFAULT 0 CHECK (is_favorite IN (0, 1)),
    rating             INTEGER CHECK (rating IS NULL OR rating BETWEEN 1 AND 10),
    notes              TEXT,
    completion_status  TEXT NOT NULL DEFAULT 'none'
        CHECK (completion_status IN ('none', 'backlog', 'playing', 'unfinished', 'completed', 'endless', 'abandoned')),
    tracking_enabled   INTEGER NOT NULL DEFAULT 1 CHECK (tracking_enabled IN (0, 1))
);
INSERT INTO game_personal_new (game_id, is_favorite, rating, notes, completion_status, tracking_enabled)
    SELECT game_id, is_favorite, rating, notes, completion_status, tracking_enabled FROM game_personal;
DROP TABLE game_personal;
ALTER TABLE game_personal_new RENAME TO game_personal;
CREATE INDEX ix_game_personal_favorite ON game_personal(is_favorite);
