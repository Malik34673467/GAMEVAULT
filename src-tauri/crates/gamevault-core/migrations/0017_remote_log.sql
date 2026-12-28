-- 1.1.0: what a phone did and when, and guests whose rights end by themselves.

CREATE TABLE remote_log (
    id          INTEGER PRIMARY KEY,
    at          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    device_id   TEXT NOT NULL,
    -- Kept as text: the entry stays readable after the phone was removed.
    device_name TEXT NOT NULL,
    action      TEXT NOT NULL,
    detail      TEXT,
    -- 0 = refused (no right) or failed
    ok          INTEGER NOT NULL DEFAULT 1 CHECK (ok IN (0, 1))
);
CREATE INDEX idx_remote_log_device ON remote_log(device_id, id);

-- Unix seconds; after that the phone may only look again.
ALTER TABLE remote_devices ADD COLUMN guest_until INTEGER;
