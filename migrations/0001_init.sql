-- Self Manager initial SQLite schema (forward-only)

CREATE TABLE IF NOT EXISTS goal (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    level TEXT NOT NULL CHECK (level IN ('year', 'quarter', 'week')),
    parent_id TEXT REFERENCES goal(id) ON DELETE RESTRICT,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 300),
    achieved_at INTEGER,
    position TEXT NOT NULL,
    CHECK (
        (level = 'year' AND parent_id IS NULL)
        OR (level IN ('quarter', 'week') AND parent_id IS NOT NULL)
    )
);
CREATE INDEX IF NOT EXISTS idx_goal_parent_pos ON goal(parent_id, position);
CREATE INDEX IF NOT EXISTS idx_goal_local_seq ON goal(local_seq);

CREATE TABLE IF NOT EXISTS small_task (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    position TEXT NOT NULL,
    repeats_daily INTEGER NOT NULL DEFAULT 0 CHECK (repeats_daily IN (0, 1)),
    reward TEXT CHECK (reward IS NULL OR length(reward) <= 300),
    penalty TEXT CHECK (penalty IS NULL OR length(penalty) <= 300),
    penalty_rev INTEGER NOT NULL DEFAULT 1,
    created_on TEXT NOT NULL,
    deleted_on TEXT
);
CREATE INDEX IF NOT EXISTS idx_small_task_local_seq ON small_task(local_seq);

CREATE TABLE IF NOT EXISTS task (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    quadrant TEXT NOT NULL DEFAULT 'inbox' CHECK (quadrant IN ('inbox', 'deadline', 'important', 'minor', 'delegated')),
    due_at INTEGER,
    link TEXT CHECK (link IS NULL OR length(link) <= 2000),
    note TEXT CHECK (note IS NULL OR length(note) <= 10000),
    reward TEXT CHECK (reward IS NULL OR length(reward) <= 300),
    penalty TEXT CHECK (penalty IS NULL OR length(penalty) <= 300),
    delegate_name TEXT CHECK (delegate_name IS NULL OR length(delegate_name) <= 100),
    auto_pushed_from TEXT CHECK (auto_pushed_from IS NULL OR auto_pushed_from IN ('important', 'minor')),
    position TEXT NOT NULL,
    completed_at INTEGER,
    completed_from TEXT CHECK (completed_from IS NULL OR completed_from IN ('deadline', 'important', 'minor', 'delegated')),
    source_goal_id TEXT REFERENCES goal(id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS idx_task_quad_pos ON task(quadrant, position);
CREATE INDEX IF NOT EXISTS idx_task_completed_at ON task(completed_at);
CREATE INDEX IF NOT EXISTS idx_task_due_at ON task(due_at);
CREATE INDEX IF NOT EXISTS idx_task_local_seq ON task(local_seq);

CREATE TABLE IF NOT EXISTS penalty_event (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('task_default', 'task_own', 'pomodoro_default', 'small_task_own')),
    task_id TEXT REFERENCES task(id) ON DELETE RESTRICT,
    small_task_id TEXT REFERENCES small_task(id) ON DELETE RESTRICT,
    source_title TEXT NOT NULL,
    text TEXT NOT NULL,
    due_at INTEGER,
    for_date TEXT,
    state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'served', 'voided')),
    served_at INTEGER
);
CREATE INDEX IF NOT EXISTS idx_penalty_state_created ON penalty_event(state, created_at);
CREATE INDEX IF NOT EXISTS idx_penalty_local_seq ON penalty_event(local_seq);

CREATE TABLE IF NOT EXISTS daily_completion (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    small_task_id TEXT NOT NULL REFERENCES small_task(id) ON DELETE RESTRICT,
    date TEXT NOT NULL,
    done_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_daily_completion_task_date ON daily_completion(small_task_id, date);
CREATE INDEX IF NOT EXISTS idx_daily_completion_local_seq ON daily_completion(local_seq);

CREATE TABLE IF NOT EXISTS focus_session (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    ended_at INTEGER NOT NULL,
    date TEXT NOT NULL,
    minutes INTEGER NOT NULL CHECK (minutes BETWEEN 1 AND 180),
    small_task_id TEXT REFERENCES small_task(id) ON DELETE RESTRICT,
    small_task_title TEXT
);
CREATE INDEX IF NOT EXISTS idx_focus_session_date ON focus_session(date);
CREATE INDEX IF NOT EXISTS idx_focus_session_local_seq ON focus_session(local_seq);

CREATE TABLE IF NOT EXISTS timetable (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 100)
);
CREATE INDEX IF NOT EXISTS idx_timetable_local_seq ON timetable(local_seq);

CREATE TABLE IF NOT EXISTS category (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 100),
    color INTEGER NOT NULL CHECK (color BETWEEN 1 AND 9)
);
CREATE INDEX IF NOT EXISTS idx_category_local_seq ON category(local_seq);

CREATE TABLE IF NOT EXISTS roadmap_item (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
    priority INTEGER NOT NULL CHECK (priority BETWEEN 1 AND 3),
    session_minutes INTEGER NOT NULL CHECK (session_minutes BETWEEN 30 AND 240 AND session_minutes % 15 = 0),
    category_id TEXT NOT NULL REFERENCES category(id) ON DELETE RESTRICT
);
CREATE INDEX IF NOT EXISTS idx_roadmap_item_local_seq ON roadmap_item(local_seq);

CREATE TABLE IF NOT EXISTS event (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    timetable_id TEXT NOT NULL REFERENCES timetable(id) ON DELETE RESTRICT,
    category_id TEXT REFERENCES category(id) ON DELETE RESTRICT,
    weekday INTEGER CHECK (weekday IS NULL OR (weekday BETWEEN 1 AND 7)),
    start_min INTEGER CHECK (start_min IS NULL OR (start_min BETWEEN 0 AND 1800)),
    end_min INTEGER CHECK (end_min IS NULL OR (end_min BETWEEN 0 AND 1800)),
    note TEXT CHECK (note IS NULL OR length(note) <= 200),
    source TEXT NOT NULL CHECK (source IN ('manual', 'import', 'roadmap')),
    roadmap_item_id TEXT REFERENCES roadmap_item(id) ON DELETE RESTRICT,
    needs_review INTEGER NOT NULL DEFAULT 0 CHECK (needs_review IN (0, 1)),
    CHECK (
        (source != 'roadmap' AND roadmap_item_id IS NULL)
        OR (source = 'roadmap' AND roadmap_item_id IS NOT NULL)
    )
);
CREATE INDEX IF NOT EXISTS idx_event_tt_day_start ON event(timetable_id, weekday, start_min);
CREATE INDEX IF NOT EXISTS idx_event_roadmap_item ON event(roadmap_item_id);
CREATE INDEX IF NOT EXISTS idx_event_local_seq ON event(local_seq);

CREATE TABLE IF NOT EXISTS setting (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    value TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_setting_local_seq ON setting(local_seq);

CREATE TABLE IF NOT EXISTS diary_key (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'retired', 'erased')),
    pin_wrap BLOB,
    recovery_wrap BLOB,
    kdf TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_diary_key_local_seq ON diary_key(local_seq);

CREATE TABLE IF NOT EXISTS diary_entry (
    id TEXT PRIMARY KEY NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    updated_by TEXT NOT NULL,
    deleted_at INTEGER,
    versions TEXT NOT NULL,
    local_seq INTEGER NOT NULL,
    date TEXT NOT NULL,
    device_id TEXT NOT NULL,
    key_id TEXT NOT NULL REFERENCES diary_key(id) ON DELETE RESTRICT,
    nonce BLOB,
    ciphertext BLOB,
    seen TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_diary_entry_date ON diary_entry(date);
CREATE INDEX IF NOT EXISTS idx_diary_entry_local_seq ON diary_entry(local_seq);

-- Device-local tables (never synced or backed up)

CREATE TABLE IF NOT EXISTS app_meta (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS timer_state (
    id INTEGER PRIMARY KEY NOT NULL CHECK (id = 1),
    run_id TEXT,
    status TEXT NOT NULL CHECK (status IN ('idle', 'running', 'paused', 'waiting')),
    phase TEXT CHECK (phase IS NULL OR phase IN ('prep', 'work', 'rest')),
    cycle INTEGER NOT NULL CHECK (cycle BETWEEN 1 AND 4),
    mode TEXT NOT NULL CHECK (mode IN ('continuous', 'stepwise')),
    phase_total_ms INTEGER NOT NULL,
    phase_ends_at INTEGER,
    remaining_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS tick_undo (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    small_task_id TEXT NOT NULL,
    date TEXT NOT NULL,
    was_done INTEGER NOT NULL CHECK (was_done IN (0, 1))
);

CREATE TABLE IF NOT EXISTS pin_attempt (
    kind TEXT PRIMARY KEY NOT NULL CHECK (kind IN ('pin', 'recovery')),
    failures INTEGER NOT NULL DEFAULT 0,
    last_failure_at INTEGER
);

CREATE TABLE IF NOT EXISTS paired_device (
    device_id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    type TEXT NOT NULL CHECK (type IN ('phone', 'computer')),
    fingerprint TEXT NOT NULL UNIQUE,
    paired_at INTEGER NOT NULL,
    last_synced_at INTEGER,
    received_seq INTEGER NOT NULL DEFAULT 0,
    acked_seq INTEGER NOT NULL DEFAULT 0,
    revoked_at INTEGER
);
