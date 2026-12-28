CREATE TABLE IF NOT EXISTS note_image (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    data TEXT NOT NULL,
    unused_since INTEGER
);
CREATE INDEX IF NOT EXISTS idx_note_image_local_seq ON note_image(local_seq);
