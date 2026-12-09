-- 0.6.0: Hardware Center & Storage Manager (expansion phase 1).

-- The Roblox app showed the picture of an experience (0.5.2) – removed again.
DELETE FROM artwork
 WHERE source = 'provider'
   AND game_id IN (SELECT id FROM games WHERE platform_id = 'roblox' AND platform_game_id = 'app');

-- Optional hardware history (only written when the user turns it on).
CREATE TABLE hw_samples (
    ts           INTEGER NOT NULL,          -- unix seconds
    cpu_pct      REAL,
    ram_pct      REAL,
    gpu_pct      REAL,
    vram_pct     REAL,
    cpu_temp     REAL,
    gpu_temp     REAL,
    gpu_power_w  REAL
);
CREATE INDEX ix_hw_samples_ts ON hw_samples(ts);

-- Free space per drive once a day (for "unusually high usage" alerts and trends).
CREATE TABLE drive_history (
    mount        TEXT NOT NULL,
    day          TEXT NOT NULL,             -- YYYY-MM-DD (local)
    total_bytes  INTEGER NOT NULL,
    free_bytes   INTEGER NOT NULL,
    PRIMARY KEY (mount, day)
);

-- Size of game install folders (measured on demand).
CREATE TABLE game_sizes (
    game_id      INTEGER PRIMARY KEY REFERENCES games(id) ON DELETE CASCADE,
    bytes        INTEGER NOT NULL,
    files        INTEGER NOT NULL,
    measured_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
