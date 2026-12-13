-- Extra folders the user added for Minecraft (portable launchers, own instance folders).
CREATE TABLE minecraft_dirs (
    path      TEXT PRIMARY KEY NOT NULL CHECK (length(trim(path)) > 0),
    added_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
