-- Snapshots taken before an outside AI app (over MCP) changes timetables, for the
-- "Hoàn lại" (undo) button. Only on this device: not synced, not in backup files.
-- A row is removed once it is used, or 5 days after it was taken.
CREATE TABLE IF NOT EXISTS ai_undo (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    client TEXT NOT NULL,
    action TEXT NOT NULL,
    timetable_id TEXT,
    timetable_name TEXT,
    snapshot TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_ai_undo_created_at ON ai_undo(created_at);
