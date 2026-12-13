-- File transfers between the PC and paired phones (resumable after a break or restart).
CREATE TABLE remote_transfers (
    id          TEXT PRIMARY KEY NOT NULL,
    device_id   TEXT NOT NULL,
    direction   TEXT NOT NULL CHECK (direction IN ('up', 'down')),
    name        TEXT NOT NULL,
    size        INTEGER NOT NULL,
    sha256      TEXT,
    done        INTEGER NOT NULL DEFAULT 0,
    state       TEXT NOT NULL DEFAULT 'running' CHECK (state IN ('running', 'complete', 'failed', 'cancelled')),
    path        TEXT,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);
CREATE INDEX idx_remote_transfers_device ON remote_transfers(device_id, updated_at);
