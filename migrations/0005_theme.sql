-- Looks the owner applied on this device, newest 10 per screen, for "go back to an earlier look".
-- Only on this device. The look in use and its pictures are rows of `setting`, which sync.
CREATE TABLE IF NOT EXISTS theme_version (
    id TEXT PRIMARY KEY NOT NULL,
    device TEXT NOT NULL CHECK (device IN ('laptop', 'phone')),
    created_at INTEGER NOT NULL,
    name TEXT NOT NULL,
    theme TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_theme_version_device ON theme_version(device, created_at);
