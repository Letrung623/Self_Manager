-- AI image reading: the user's API key, sealed under a PIN plus a device secret.
-- The row syncs to paired devices; it never goes into a backup file.
CREATE TABLE IF NOT EXISTS ai_key (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    provider TEXT,
    region TEXT,
    model TEXT,
    key_hint TEXT,
    wrap BLOB,
    kdf TEXT
);
CREATE INDEX IF NOT EXISTS idx_ai_key_local_seq ON ai_key(local_seq);

-- Wrong AI PINs on this device. Not synced.
CREATE TABLE IF NOT EXISTS ai_attempt (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    failures INTEGER NOT NULL DEFAULT 0,
    last_failure_at INTEGER
);
INSERT OR IGNORE INTO ai_attempt (id, failures, last_failure_at) VALUES (1, 0, NULL);
