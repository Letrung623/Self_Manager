CREATE TABLE IF NOT EXISTS note_file (
    note_id TEXT PRIMARY KEY NOT NULL,
    file_name TEXT NOT NULL,
    file_hash TEXT NOT NULL,
    body_hash TEXT NOT NULL,
    version TEXT NOT NULL
);
