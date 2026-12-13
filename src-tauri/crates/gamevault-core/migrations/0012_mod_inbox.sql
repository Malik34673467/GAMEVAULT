-- Mods that could not be assigned to a game yet ("Nicht zugeordnet").
-- GAMEVAULT keeps its own copy (stored_path), so the original download may be deleted.
CREATE TABLE mod_inbox (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    name         TEXT NOT NULL,
    stored_path  TEXT NOT NULL,
    size_bytes   INTEGER NOT NULL DEFAULT 0,
    added_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
