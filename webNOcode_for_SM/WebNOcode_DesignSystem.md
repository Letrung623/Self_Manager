# WebNOcode_DesignSystem.md — Self Manager

## 0. For the implementing agents

- This file and `WebNOcode_DesignSystem.commands.json` are the source of truth for data model, UI-core commands and device protocol. They supersede sections 4 and 10 of `WebNOcode_ideas.md`; differences are listed in section 8. Rules (BR), use cases (UC), messages and criteria (AC) stay in `WebNOcode_ideas.md`; extra criteria (P) in `WebNOcode_tech.md`.
- This is an installed app. No FastAPI, PostgreSQL, Docker, HTTP API, JWT or hosted service may be added. `commands.json` replaces the usual OpenAPI file.
- Run the spikes in section 10 first. Then: SQL migrations → repos → services → commands → contract tests → import → sync → backup → UI wiring → end-to-end tests. Name tests as in section 7.
- Layer rule: `commands → services → repos`. Business rules, validation and lock checks live only in services.
- If something here cannot be built, stop and send a build report back to /webnocode-designsystem; do not redesign silently.

## 1. Architecture

```mermaid
flowchart LR
  subgraph Device["One device: Windows or Android"]
    UI["Svelte UI (mockup HTML and CSS)"] -->|"Tauri commands"| CMD["Command handlers"]
    CMD --> SVC["Services: rules"]
    SVC --> REPO["Repos"]
    REPO --> DB[("SQLite")]
    SVC --> PLAT["Platform traits"]
    PLAT --> OS["OS: alarm, key store, OCR, files"]
    SVC -->|"events"| UI
    SYNC["Sync service"] --> REPO
  end
  SYNC <-->|"TLS 1.3, same network only"| PEER["Paired device: same app"]
```

One process per device. Repository layout:

- `ui/` — Svelte app; `ui/src/lib/api.ts` is the only file that calls commands.
- `crates/core/` — everything below; no Tauri dependency.
- `crates/app/` — Tauri setup, command handlers (convert and delegate only), window and lifecycle events, Windows adapters.
- `plugins/platform-android/` — Kotlin plugin behind the platform traits.
- `migrations/` — numbered plain-SQL files.
- `fixtures/` — synthetic timetables; never real student data.

Core modules (`crates/core/src/<module>/` with `service.rs` and `repo.rs`):

| Module | Responsibility | Features |
|---|---|---|
| `tasks` | Tasks, auto-push, overdue | F-001 to F-004 |
| `penalties` | Create, serve and void penalties | F-004, F-007 |
| `pomodoro` | Small tasks, timer, sessions, day close | F-005 to F-007 |
| `timetable` | Timetables, events, categories, week view | F-009 to F-011 |
| `import` | One parser per format, behind `TimetableParser` | F-008 |
| `roadmap` | Placement, time figures | F-012 |
| `goals` | Goal tree | F-013 |
| `diary` | Keys, lock, pages | F-014 to F-016 |
| `sync` | Pairing, transport, merge, invariant repair | F-017, F-018 |
| `backup` | Export, inspect, restore | F-019 |
| `settings` | Preferences, device identity | F-020 |
| `platform` | Traits `Clock`, `Random`, `Alarm`, `Secrets`, `Discovery`, `Ocr`, `Qr`, `Files`, with fakes | all |

A module calls another only through its service. A cross-module action runs in one database transaction, passed in by the calling service. All writes go through one writer queue, so there are no write races inside a device.

**Scheduler.** One core task evaluates rules at start, on resume, every minute, at 00:00, and after each merge or restore, in this order: (1) if peers are paired, at start wait for a sync for at most 10 s; (2) reconcile the timer; (3) BR-01; (4) BR-03 and BR-04; (5) close each missed day; (6) void penalties per BR-05. The UI renders at once; only penalty popups wait for step 4.

## 2. Main flows

### Sync between two devices

```mermaid
sequenceDiagram
  participant A as Laptop
  participant B as Phone
  A->>B: mDNS finds the device, TCP connect, TLS 1.3 with both certificates
  Note over A,B: Each side checks the other's pinned fingerprint
  A->>B: hello (sync_version, clock, last sequence received from B)
  B->>A: hello (sync_version, clock, last sequence received from A)
  A->>B: batches of rows changed since B's last sequence
  B->>B: merge one batch in one transaction, raise local sequence
  B->>A: ack (sequence)
  B->>A: batches of rows changed since A's last sequence
  A->>B: ack (sequence)
  Note over A,B: Both repair invariants, rerun the rules, then push live changes
```

### An overdue task

```mermaid
sequenceDiagram
  participant S as Scheduler
  participant T as tasks
  participant P as penalties
  participant U as UI
  S->>T: evaluate(now)
  T->>T: push tasks due within 72 h to Deadline
  T->>P: tasks now past due
  P->>P: insert task_default and task_own if their ids do not exist
  P-->>U: penalty_created
  U->>U: popup and red banner
  U->>P: penalty.serve(id)
  P-->>U: served, banner hidden when none is pending
```

## 3. Database

SQLite, WAL mode, `foreign_keys=ON`, `synchronous=FULL`. Text dates are local `YYYY-MM-DD`; timestamps are INTEGER UTC milliseconds; booleans are INTEGER 0 or 1.

```mermaid
erDiagram
  goal ||--o{ goal : "parent of"
  goal ||--o{ task : "creates"
  small_task ||--o{ daily_completion : "ticked on"
  small_task ||--o{ focus_session : "worked on"
  timetable ||--o{ event : "contains"
  category ||--o{ event : "colours"
  category ||--o{ roadmap_item : "colours"
  roadmap_item ||--o{ event : "placed as"
  diary_key ||--o{ diary_entry : "encrypts"
  task ||--o{ penalty_event : "triggers"
  small_task ||--o{ penalty_event : "triggers"
```

### Columns of every synced table

Synced tables: `task`, `penalty_event`, `small_task`, `daily_completion`, `focus_session`, `timetable`, `category`, `event`, `roadmap_item`, `goal`, `setting`, `diary_key`, `diary_entry`.

| Column | Type | Null | Meaning |
|---|---|---|---|
| `id` | TEXT PK | no | UUIDv7 unless a fixed form is given below |
| `created_at` | INTEGER | no | |
| `updated_at` | INTEGER | no | |
| `updated_by` | TEXT | no | device id |
| `deleted_at` | INTEGER | yes | tombstone; normal queries filter `deleted_at IS NULL` |
| `versions` | TEXT JSON | no | field name → hybrid logical clock stamp, including `deleted_at` |
| `local_seq` | INTEGER | no | value of this device's change counter at the last local or merged change; never sent |

Index on `local_seq` in each. Foreign keys are `ON DELETE RESTRICT`, as rows are never physically deleted (only diary ciphertext is blanked). No owner column: one owner per installation. `CHECK` constraints enforce the lengths and enums of `commands.json`.

### task
| Column | Type | Null | Default / constraint |
|---|---|---|---|
| title | TEXT | no | trimmed, 1-200 |
| quadrant | TEXT | no | `inbox`; enum |
| due_at | INTEGER | yes | required by service for `important`, `minor` |
| link, note, reward, penalty, delegate_name | TEXT | yes | empty is stored as NULL |
| auto_pushed_from | TEXT | yes | `important` or `minor`; cleared when the owner moves the task |
| position | TEXT | no | fractional index within a quadrant, tie-break `id` |
| completed_at | INTEGER | yes | |
| completed_from | TEXT | yes | set with `completed_at` |
| source_goal_id | TEXT FK goal | yes | |

Indexes: (`quadrant`, `position`), (`completed_at`), (`due_at`). Completing keeps `quadrant`, also copied into `completed_from`. `overdue` is computed, never stored.

### penalty_event
| Column | Type | Null | Default / constraint |
|---|---|---|---|
| kind | TEXT | no | enum |
| task_id | TEXT FK task | yes | task kinds only |
| small_task_id | TEXT FK small_task | yes | `small_task_own` only |
| source_title, text | TEXT | no | snapshots |
| due_at | INTEGER | yes | task kinds |
| for_date | TEXT | yes | Pomodoro kinds |
| state | TEXT | no | `pending` |
| served_at | INTEGER | yes | |

Fixed ids: `task_default:<task>`, `task_own:<task>`, `pomodoro_default:<date>`, `small_task_own:<small_task>:<penalty_rev>`. Insert-if-absent, whatever the state, gives "at most once". Index (`state`, `created_at`). No delete.

### small_task
| Column | Type | Null | Default / constraint |
|---|---|---|---|
| title | TEXT | no | 1-200 |
| position | TEXT | no | fractional index |
| repeats_daily | INTEGER | no | 0 |
| reward, penalty | TEXT | yes | |
| penalty_rev | INTEGER | no | 1; +1 whenever `penalty` text changes |
| created_on | TEXT | no | local date |
| deleted_on | TEXT | yes | local date, set with `deleted_at` |

### daily_completion
Columns: `small_task_id` (FK, not null), `date` (TEXT, not null), `done_at` (INTEGER, not null). Fixed id `<small_task>:<date>`. Unticking sets `deleted_at`; ticking again clears it. Index (`small_task_id`, `date`).

**Done is derived, so 00:00 needs no writes:**
- repeating: done on date D iff a live completion exists for D;
- non-repeating: done by D iff a live completion exists with `date` ≤ D;
- visible today: not deleted, and (repeating, or not done before today);
- open at the end of D: `created_on` ≤ D, `deleted_on` null or > D, and not done on/by D.

### focus_session
Columns: `ended_at`, `date`, `minutes` (1-180), `small_task_id` (FK, null), `small_task_title` (null). Fixed id `<timer run id>:<cycle>`, so reconciling twice is harmless. Index (`date`).

### timetable
Column `name` (1-100). The active one is the setting `active_timetable_id`.

### category
Columns: `name` (1-100), `color` (1-9). Case-insensitive uniqueness is checked by the service, not by the database, because a merge may briefly break it.

### event
| Column | Type | Null | Default / constraint |
|---|---|---|---|
| timetable_id | TEXT FK | no | |
| category_id | TEXT FK | yes | null only for unfinished import rows |
| weekday | INTEGER | yes | 1-7 |
| start_min, end_min | INTEGER | yes | minutes from 00:00 of `weekday`, 0-1800; 00:00–06:00 of a night is stored as 1440-1800 |
| note | TEXT | yes | ≤200 |
| source | TEXT | no | enum |
| roadmap_item_id | TEXT FK | yes | not null iff `source`='roadmap' |
| needs_review | INTEGER | no | 0 |

Index (`timetable_id`, `weekday`, `start_min`), (`roadmap_item_id`). `issues` in the contract is computed: `incomplete` (a null weekday, time or category), `too_short`, `outside_day_part`, `overlap`. `event.save` refuses to store issues; only import and merge may leave them. Clock conversion: a time before 07:00 means the night part, +1440.

### roadmap_item
Columns: `title` (1-200), `priority` (1-3), `session_minutes` (30-240, multiple of 15), `category_id` (FK, not null).

### goal
Columns: `level`, `parent_id` (FK goal, null iff `year`), `title` (1-300), `achieved_at` (null), `position`. Index (`parent_id`, `position`). Deleting cascades tombstones in the service.

### setting
Fixed id = key; `value` TEXT JSON. One row per key so different settings merge independently. Keys are the fields of `Settings` in the contract plus `active_timetable_id`; `first_launch_done` is synced too.

### diary_key
| Column | Type | Null | Meaning |
|---|---|---|---|
| status | TEXT | no | `active`, `retired` (replaced by another key), `erased` |
| pin_wrap | BLOB | yes | null after restoring on a new device |
| recovery_wrap | BLOB | yes | |
| kdf | TEXT JSON | no | Argon2id parameters and one salt per wrap |

`id` is the key id. `pin_wrap`, `recovery_wrap` and `kdf` merge as one unit. Status merges by rank: `erased` > `retired` > `active`.

### diary_entry
| Column | Type | Null | Meaning |
|---|---|---|---|
| date | TEXT | no | |
| device_id | TEXT | no | writer; fixed id `<date>:<device_id>` |
| key_id | TEXT FK diary_key | no | |
| nonce, ciphertext | BLOB | yes | blanked when the key is erased |
| seen | TEXT JSON | no | device id → clock stamp of every version of this date the writer had read |

Plaintext before encryption is JSON `{text, device_name}`; associated data is `date|device_id|key_id`. Each device writes only its own row, so ciphertexts never overwrite each other. All columns of a row merge as one unit. Index (`date`).

**Reading a date (diary unlocked):** drop rows covered by another row's `seen`. One left → show it. Several left → if one text contains another, keep the longer; otherwise join them, oldest first, with "--- Bản từ <tên máy> ---". Write the result to this device's row with `seen` covering all. The result depends only on the rows, so every device reaches the same text.

### Device-local tables (never synced or backed up)
| Table | Columns |
|---|---|
| `app_meta` | key, value: `device_id`, `device_name`, `last_closed_date`, `change_counter` |
| `timer_state` | single row: `run_id`, `status`, `phase`, `cycle`, `mode`, `phase_total_ms`, `phase_ends_at`, `remaining_ms` |
| `tick_undo` | `seq` PK, `small_task_id`, `date`, `was_done`; cleared when the date changes |
| `pin_attempt` | `kind` PK (`pin`, `recovery`), `failures`, `last_failure_at` |
| `paired_device` | `device_id` PK, `name`, `type`, `fingerprint` unique, `paired_at`, `last_synced_at`, `received_seq`, `acked_seq`, `revoked_at` |

`last_closed_date` starts as the day before the first launch.

### OS key store (never in the database, logs or backups)
- `tls_key`: this device's private key.
- `diary_secret:<key_id>`: 32 random bytes, the `pair_secret` of BR-17.

## 4. Auth and permissions

No accounts or passwords. Three gates, all enforced in services:

1. **Local owner**: whoever uses the OS account. All non-diary commands.
2. **Diary lock**: the diary key is in memory only while unlocked and is zeroed on lock. Lock on `diary.lock`, when the UI leaves the diary pages, after 60 s in background, and on exit. While locked, `diary.list`, `get` and `save` return LOCKED.
3. **Paired device**: mutual TLS 1.3 with a pinned certificate fingerprint. `device_id` = SHA-256 of the public key.

| Resource | Owner | Owner, diary unlocked | Paired device | Others |
|---|---|---|---|---|
| tasks, small tasks, timetables, categories, roadmap, goals, settings | read, create, update, delete | same | merge | none |
| penalties | read, serve | same | merge | none |
| focus sessions, daily completions | read through counters | same | merge | none |
| diary pages | none | read, create, update | merge ciphertext | none |
| diary keys | set up; change with PIN or recovery code; erase with phrase | same | merge wraps; receives `diary_secret` at pairing | none |
| paired devices | pair, revoke | same | none | none |
| backup | export; restore with password | same | none | none |

**Diary cryptography.** Random 256-bit diary key. `pin_wrap` = XChaCha20-Poly1305 with a key from Argon2id(password = PIN, salt, secret = `diary_secret`), 64 MiB, 3 passes, 1 lane. `recovery_wrap` the same, with the recovery code and no secret. The code has 16 characters from the 32-symbol alphabet A-Z and 2-9 without I and O; input ignores case, spaces and dashes. Wrong PIN = failed authentication of the wrap; no separate PIN hash exists. Changing the PIN rewrites only `pin_wrap`.

**Attempt delay.** From the fifth consecutive failure: 30 s × 2^(failures−5), at most 3600 s, counted from `last_failure_at`. If the clock reads earlier than `last_failure_at`, the full wait applies.

**Other guards.** Strict content security policy: own files and Tauri IPC only. `task.openLink` opens only the stored link of that task, and only `http` or `https`. The webview has no file system, shell or HTTP permission. Logs carry ids, counts and error codes only.

## 5. API contract

Full schemas: `WebNOcode_DesignSystem.commands.json`. A failure rejects with `{code, message, details}`; `message` is final Vietnamese copy and `details.reason` a stable English key. Any command may also return IO.

| ID | Command | Feature | Screen | Errors |
|---|---|---|---|---|
| C-00 | `task.list` | F-001, F-003, F-004 | S-01 | VALIDATION |
| C-01 | `task.create` | F-001 | S-01 | VALIDATION |
| C-02 | `task.update` | F-002 | S-01 | VALIDATION, NOT_FOUND |
| C-03 | `task.move` | F-001 | S-01 | VALIDATION, NOT_FOUND, CONFLICT |
| C-04 | `task.complete` | F-003 | S-01 | NOT_FOUND, CONFLICT |
| C-05 | `task.restore` | F-003 | S-01 | VALIDATION, NOT_FOUND, CONFLICT |
| C-06 | `penalty.serve` | F-004 | S-01 | NOT_FOUND, CONFLICT |
| C-07 | `task.delete` | F-002 | S-01 | NOT_FOUND |
| C-08 | `smallTask.create` | F-005 | S-02 | VALIDATION |
| C-09 | `smallTask.update` | F-005 | S-02 | VALIDATION, NOT_FOUND |
| C-10 | `smallTask.setDone` | F-005 | S-02 | NOT_FOUND |
| C-10 | `smallTask.undoLastTick` | F-005 | S-02 | CONFLICT |
| C-11 | `smallTask.reorder` | F-005 | S-02 | NOT_FOUND |
| C-12 | `smallTask.delete` | F-005 | S-02 | NOT_FOUND |
| C-13 | `timer.start` | F-006 | S-00, S-02 | CONFLICT |
| C-13 | `timer.pause` | F-006 | S-00, S-02 | CONFLICT |
| C-13 | `timer.resetPhase` | F-006 | S-00, S-02 | CONFLICT |
| C-13 | `timer.get` | F-006 | S-00, S-02 | none |
| C-14 | `timetable.import` | F-008 | S-03 | VALIDATION, UNSUPPORTED, IO |
| C-15 | `timetable.create` | F-008, F-010 | S-03, S-13 | VALIDATION |
| C-15 | `timetable.list` | F-010 | S-13 | none |
| C-15 | `timetable.rename` | F-010 | S-13 | VALIDATION, NOT_FOUND |
| C-15 | `timetable.delete` | F-010 | S-13 | NOT_FOUND, CONFLICT |
| C-16 | `timetable.activate` | F-008, F-010 | S-04, S-13 | NOT_FOUND, CONFLICT |
| C-17 | `event.save` | F-009 | S-04 | VALIDATION, NOT_FOUND, CONFLICT |
| C-18 | `event.delete` | F-009 | S-04 | NOT_FOUND |
| C-19 | `category.list` | F-009 | S-04 | none |
| C-19 | `category.save` | F-009 | S-04 | VALIDATION, NOT_FOUND, CONFLICT |
| C-20 | `category.delete` | F-009 | S-04 | NOT_FOUND, CONFLICT |
| C-21 | `timetable.week` | F-011 | S-05 | NOT_FOUND |
| C-22 | `roadmap.list` | F-012 | S-06 | none |
| C-22 | `roadmap.save` | F-012 | S-06, S-07 | VALIDATION, NOT_FOUND |
| C-23 | `roadmap.delete` | F-012 | S-06 | NOT_FOUND |
| C-24 | `roadmap.place` | F-012 | S-06 | NOT_FOUND, CONFLICT |
| C-25 | `goal.tree` | F-013 | S-07 | none |
| C-26 | `goal.save` | F-013 | S-07 | VALIDATION, NOT_FOUND |
| C-27 | `goal.setAchieved` | F-013 | S-07 | NOT_FOUND |
| C-28 | `goal.delete` | F-013 | S-07 | NOT_FOUND, CONFLICT |
| C-29 | `goal.toTask` | F-013 | S-07 | NOT_FOUND, CONFLICT |
| C-30 | `diary.setup` | F-014 | S-14 | VALIDATION, CONFLICT |
| C-31 | `diary.unlock` | F-014 | S-08 | AUTH_FAILED, RATE_LIMITED, CONFLICT |
| C-32 | `diary.lock` | F-014 | S-09 | none |
| C-33 | `diary.changePin` | F-016 | S-12 | AUTH_FAILED, RATE_LIMITED, VALIDATION |
| C-33 | `diary.newRecoveryCode` | F-016 | S-12 | AUTH_FAILED, RATE_LIMITED |
| C-34 | `diary.recover` | F-016 | S-08 | AUTH_FAILED, RATE_LIMITED, VALIDATION |
| C-34 | `diary.erase` | F-016 | S-08 | VALIDATION |
| C-35 | `diary.list` | F-015 | S-09, S-10 | LOCKED, VALIDATION |
| C-36 | `diary.save` | F-014, F-015 | S-09, S-11 | LOCKED, VALIDATION |
| C-37 | `diary.get` | F-014, F-015 | S-09, S-10 | LOCKED, VALIDATION |
| C-40 | `settings.get` | F-006, F-020 | S-00, S-02, S-12 | none |
| C-40 | `settings.update` | F-006, F-020 | S-02, S-12, S-16 | VALIDATION |
| C-41 | `pair.offer` | F-017 | S-12 | NETWORK |
| C-41 | `pair.stopOffer` | F-017 | S-12 | none |
| C-42 | `pair.accept` | F-017 | S-12 | VALIDATION, AUTH_FAILED, NETWORK, VERSION |
| C-42 | `pair.resolveDiary` | F-017 | S-12 | AUTH_FAILED, RATE_LIMITED, NOT_FOUND, NETWORK |
| C-42 | `pair.cancel` | F-017 | S-12 | NOT_FOUND |
| C-43 | `pair.revoke` | F-017 | S-12 | NOT_FOUND |
| C-44 | `sync.status` | F-017, F-018 | S-00, S-12 | none |
| C-45 | `backup.export` | F-019 | S-15 | VALIDATION, IO |
| C-46 | `backup.inspect` | F-019 | S-15 | AUTH_FAILED, VERSION, IO, VALIDATION |
| C-46 | `backup.restore` | F-019 | S-15 | AUTH_FAILED, VERSION, IO, VALIDATION, RATE_LIMITED |
| C-47 | `smallTask.list` | F-005, F-007 | S-02 | none |
| C-48 | `timetable.get` | F-008, F-009 | S-04 | NOT_FOUND |
| C-49 | `app.state` | F-020 | S-00 | none |
| C-50 | `diary.status` | F-014, F-016 | S-08, S-12, S-14 | none |
| C-51 | `device.rename` | F-017 | S-12 | VALIDATION |
| C-52 | `system.openSettings` | F-006, F-017 | S-02, S-12 | UNSUPPORTED |
| C-53 | `task.openLink` | F-002 | S-01 | NOT_FOUND, VALIDATION, UNSUPPORTED |
| C-54 | `diary.unify` | F-014, F-018 | S-08 | AUTH_FAILED, RATE_LIMITED, CONFLICT |

Core-to-UI events: `data_changed`, `timer_phase_ended`, `day_changed`, `penalty_created`, `sync_status_changed`, `diary_locked`.

Behaviour not visible in the schemas:
- `task.move`: without `due_at` the existing one is kept; for `important` and `minor` the resulting due must be in the future. The returned `quadrant` may be `deadline` (BR-02). A done task returns CONFLICT; use `task.restore`.
- `task.restore` without `quadrant` uses `completed_from` and accepts a past due (AC-14). With another quadrant it follows `task.move`.
- `goal.delete`: `confirmed_count` is the number shown to the owner, the goal itself included. If it changed meanwhile, CONFLICT with `details.count`.
- `event.save` with an `id` whose source is `roadmap` keeps its source and may not overlap anything; a manual event may displace 🧭 events, returned in `moved`. A new manual event outside the active timetable also follows this within its own timetable.
- `timetable.import` creates an inactive timetable. `timetable.activate` refuses while any event has `issues`, clears `needs_review`, switches, then runs BR-12 for each item with missing sessions.
- `timer.start` continues a paused or waiting timer, otherwise starts a new run. `waiting` is the stepwise stop between cycles.
- `pair.accept` returns `diary_pins_required` when both devices have diaries; nothing is stored on either side until `pair.resolveDiary` succeeds.
- `backup.restore` requires `recovery_code` when this device's active diary key differs from the backup's; `inspect` tells.

### Device protocol, `sync_version` 1

- **Discovery**: mDNS service `_selfmanager._tcp.local`, random port, TXT `v=1` and `id` = first 16 hex digits of `device_id`. No name or other data. Active only while the app is open (Android: foreground).
- **Address rule**: dial and accept only private, link-local and unique-local addresses. Never resolve internet names.
- **Pairing QR**: compact JSON `{v, device_id, name, type, fingerprint, addresses[], port, token, expires_at}`; `token` is 32 random bytes, single use, 5 minutes, renewed while Settings shows the QR.
- **Pairing**: the scanner connects and checks the fingerprint → `pair_request {token, name, type, diary_key_id?}` → the QR device checks the token in constant time → `pair_offer {name, diary_key?, diary_secret?}` → the scanner finishes diary steps → `pair_commit {diary_key?, diary_secret?}` → `pair_done`. Either side stores trust only at the last two messages. A lost connection before that leaves no trace.
- **Framing**: 4-byte length, then UTF-8 JSON; binary as base64; at most 4 MiB.
- **Messages**: `hello`, `batch {rows, up_to_seq, last}`, `ack {seq}`, `ping`, `error {code}`, `bye`.
- **Row order in a snapshot**: `setting`, `category`, `goal` (year, quarter, week), `roadmap_item`, `timetable`, `event`, `task`, `small_task`, `daily_completion`, `focus_session`, `penalty_event`, `diary_key`, `diary_entry`, so parents always arrive first. One batch = one transaction.
- **Checks**: equal `sync_version`, otherwise VERSION and nothing applied. Clock difference over 1 hour → status `clock_skew`, nothing applied. Rows failing schema checks abort the batch.
- **Two simultaneous connections**: keep the one opened by the smaller `device_id`.
- **Forwarding**: a merged row that changed something gets a new `local_seq` and so reaches other paired devices; a merge that changes nothing does not, so forwarding ends.

### Merge and repair

Per field, the larger clock stamp wins; ties are broken by device id inside the stamp. Exceptions: `penalty_event.state` by rank `served` > `voided` > `pending`; `diary_key` and `diary_entry` as in section 3.

After a merge, every device runs the same deterministic repairs:
1. Categories with equal names (case-insensitive): keep the oldest (`created_at`, then `id`), repoint events and items, delete the rest.
2. An item with more 🧭 events in a timetable than its priority: keep the oldest ones, delete the surplus.
3. Children of a deleted goal, timetable or item are deleted as well.
4. `active_timetable_id` pointing to a deleted timetable → the newest remaining one, or null.
5. Two `active` diary keys: the older is kept. A device whose pages use the newer one reports `needs_unify` and asks for both PINs (`diary.unify`), re-encrypts its pages, and marks the newer key `retired`. No page is dropped meanwhile.
6. Pages under an `erased` key are blanked.

Overlapping events are kept and shown with `issues: ["overlap"]`.

## 6. Conventions

- Ids UUIDv7; times UTC in storage and contract, dates local. Only `Clock` reads the time.
- Every list that can grow is paged by 50 (`done_cursor`, `cursor`); timetables, goals and small tasks are returned whole.
- Text is trimmed and Unicode NFC; an empty optional text is NULL.
- Error shape `{code, message, details}` everywhere. No panics across the command boundary.
- Money, prices, stock and debt do not exist, so there is no `audit_log`; penalties are voided, never deleted.
- Migrations are forward-only. Before one runs, the database is copied to `selfmanager.bak-<version>`; the last copy is kept.
- UI: one component per dialog and card; original `data-id`, class names and Vietnamese labels kept; inline demo data removed. No diary text in browser storage; spell-check and autocomplete off in the diary editor.
- Backup file: magic `SMBK`, format version, Argon2id parameters, salt, nonce, then one XChaCha20-Poly1305 block holding JSON of all synced rows; the header is associated data.

**Timer and Android alarms.** When a phase starts in continuous mode, all remaining phase ends of the run (at most 9) are scheduled at once with `AlarmManager.setAlarmClock`; stepwise schedules up to its next stop. The Kotlin receiver plays the bell and shows the notification by itself, so no core code must be alive. Pause, reset and duration changes cancel and reschedule. On return, the core advances from `phase_ends_at` and records the finished work phases.

**Placement.** For each item (priority descending, then `created_at`), list all valid starts for one session, prefer weekdays without a session of that item, pick one with `Random`, and repeat with the updated timetable. `free_min` in the figures is simple subtraction (BR-16) and may be positive while no gap is long enough.

**Import.** Type is checked by content, not extension alone. Parsers return rows `{subject, weekday?, start?, end?, room?, confident}`; one shared step applies BR-14, merges consecutive periods and creates categories. NTU layouts are recognised by their header cells ("Tiết" with "Thứ 2"…, or "Mã NH" with "T2"…). In images, table lines are detected first and OCR runs per cell, so a subject's height gives its periods.

## 7. Test plan

Levels: unit = core with fakes; contract = command handlers against the schemas; multi = 2 or 3 in-process cores over the real protocol; ui = Playwright with a fake command layer; e2e = built app on Windows or the Android emulator.

| AC | Level | Test name |
|---|---|---|
| AC-01 | unit | `ac_01_move_to_important_sets_due` |
| AC-02 | ui, unit | `ac_02_cancel_or_past_due_keeps_inbox` |
| AC-03 | unit | `ac_03_due_within_72h_lands_in_deadline` |
| AC-04 | unit | `ac_04_auto_push_at_exactly_72h` |
| AC-05 | unit | `ac_05_delegated_never_pushed_or_overdue` |
| AC-06 | unit | `ac_06_overdue_one_second_after_due` |
| AC-07 | unit, ui | `ac_07_default_and_own_penalty_fire` |
| AC-08 | unit | `ac_08_penalty_fires_once_per_task` |
| AC-09 | ui, contract | `ac_09_later_keeps_banner_serve_clears` |
| AC-10 | unit | `ac_10_overdue_found_at_next_start` |
| AC-11 | contract | `ac_11_mandatory_due_and_details_persist` |
| AC-12 | unit | `ac_12_delete_task_keeps_penalty` |
| AC-13 | unit, ui | `ac_13_complete_and_restore` |
| AC-14 | unit | `ac_14_restore_after_due_is_overdue` |
| AC-15 | unit | `ac_15_rollover_list_state` |
| AC-16 | unit | `ac_16_daily_penalty_only_if_open` |
| AC-17 | unit | `ac_17_missed_midnights_each_closed_once` |
| AC-18 | contract | `ac_18_undo_ticks_in_reverse` |
| AC-19 | unit | `ac_19_continuous_run_130_minutes` |
| AC-20 | unit | `ac_20_stepwise_stops_without_prep_repeat` |
| AC-21 | unit | `ac_21_reset_phase_records_nothing` |
| AC-22 | e2e android | `ac_22_alarm_rings_screen_off_and_killed` |
| AC-23 | unit | `ac_23_current_is_first_open` |
| AC-24 | unit, ui | `ac_24_reward_and_five_of_four` |
| AC-25 | contract | `ac_25_event_boundaries` |
| AC-26 | unit | `ac_26_night_event_across_midnight` |
| AC-27 | ui | `ac_27_week_grid_collapse_and_readonly` |
| AC-28 | e2e both | `ac_28_import_school_layouts_offline` |
| AC-29 | unit, ui | `ac_29_no_table_and_overlap_block` |
| AC-30 | unit | `ac_30_import_ics_xlsx_csv` |
| AC-31 | unit, ui | `ac_31_timetables_kept_and_reopened` |
| AC-32 | unit | `ac_32_place_three_on_three_days` |
| AC-33 | unit | `ac_33_place_partial_reports_missing` |
| AC-34 | unit | `ac_34_place_full_keeps_item` |
| AC-35 | unit | `ac_35_activate_places_in_new_only` |
| AC-36 | unit | `ac_36_fixed_event_displaces_roadmap` |
| AC-37 | contract | `ac_37_category_in_use_refused` |
| AC-38 | unit | `ac_38_free_time_figures` |
| AC-39 | unit | `ac_39_goal_progress_manual_parents` |
| AC-40 | unit | `ac_40_goal_to_task_once` |
| AC-41 | unit | `ac_41_goal_delete_cascades` |
| AC-42 | unit, e2e both | `ac_42_no_plaintext_and_auto_lock` |
| AC-43 | unit | `ac_43_pin_delay_survives_restart` |
| AC-44 | unit, ui | `ac_44_diary_keeps_opened_date` |
| AC-45 | ui | `ac_45_old_page_cancel_and_save` |
| AC-46 | unit | `ac_46_recovery_code_flow` |
| AC-47 | contract | `ac_47_erase_needs_exact_phrase` |
| AC-48 | unit | `ac_48_copied_files_stay_locked` |
| AC-49 | multi, e2e both | `ac_49_two_devices_identical` |
| AC-50 | multi | `ac_50_field_level_merge` |
| AC-51 | multi | `ac_51_both_diary_edits_kept` |
| AC-52 | multi | `ac_52_late_sync_voids_penalty` |
| AC-53 | multi | `ac_53_untrusted_peers_refused` |
| AC-54 | e2e both | `ac_54_no_external_traffic_no_plaintext` |
| AC-55 | multi | `ac_55_interrupted_and_version_mismatch` |
| AC-56 | multi | `ac_56_both_diaries_paired_with_both_pins` |
| AC-57 | unit, e2e windows | `ac_57_restore_on_fresh_install` |
| AC-58 | unit | `ac_58_bad_backup_changes_nothing` |
| AC-59 | unit, ui | `ac_59_night_off_keeps_events` |
| AC-60 | e2e both | `ac_60_fresh_offline_install` |
| AC-61 | multi | `ac_61_logs_hold_no_content` |
| P-01 | contract | `p_01_move_requires_due` |
| P-02 | contract | `p_02_only_web_links_open` |
| P-03 | contract | `p_03_penalty_cannot_be_deleted` |
| P-04 | e2e windows | `p_04_tray_keeps_timer` |
| P-05 | unit, multi | `p_05_day_close_idempotent` |
| P-06 | contract | `p_06_import_size_and_type` |
| P-07 | property | `p_07_placement_invariants` |
| P-08 | contract | `p_08_goal_parent_level` |
| P-09 | contract | `p_09_diary_locked_commands` |
| P-10 | contract | `p_10_diary_future_date` |
| P-11 | multi | `p_11_pairing_token_single_use` |
| P-12 | property | `p_12_three_device_convergence` |
| P-13 | unit | `p_13_backup_excludes_secrets` |
| P-14 | ui, e2e windows | `p_14_csp_blocks_remote` |
| P-15 | e2e both | `p_15_upgrade_keeps_data` |

Every command also gets a contract test `contract_<command>` covering one success and each listed error.

## 8. Decisions

| Decision | Reason | Rejected alternative |
|---|---|---|
| Local modular core with commands instead of the skill's fixed FastAPI, PostgreSQL and OpenAPI | The owner locked the stack and forbids servers | A local HTTP server inside the app: an open port and extra parts for no gain |
| Small-task "done" derived from `daily_completion`; ideas' `done_at` and `archived_on` dropped | A rollover write made by one device at 08:00 would erase a tick made on another at 07:00 | Resetting rows at 00:00 |
| `small_task_own` id carries `penalty_rev` | BR-07 fires again only after the text is edited | Revision inside the snapshot text |
| Event weekday, time and category may be null in storage | Unreadable import fields stay blank for review (U-03) | Guessing values |
| One diary row per date and device with a `seen` map; ideas' single row per date dropped | Two offline edits must both survive although the syncing device is locked | Last writer wins on ciphertext |
| `diary_secret` is stored per diary key | Pairing must work whichever device owns the diary | One global pair secret |
| Pairing two devices that both have diaries asks for both PINs, not only the scanner's (BR-19) | The shared key can only be unwrapped with the QR device's PIN; sending it unwrapped would bypass the lock | Requiring the QR device to be unlocked beforehand |
| PINs created separately on two paired but offline devices are unified later with both PINs | Otherwise one set of pages becomes unreadable | Dropping the newer key |
| A served penalty stays served in any merge | BR-05 leaves served ones alone | Pure last-writer-wins |
| At start, wait up to 10 s for a sync before judging penalties | Avoids false penalty popups on a laptop that was off for days | Always judging at once, then voiding |
| Android bell by pre-scheduled alarm clocks, no foreground service | Works with the app process dead, simpler, less battery | Foreground service; it stays the spike fallback |
| Additional commands C-47 to C-54, and `pair.stopOffer`, `pair.resolveDiary`, `pair.cancel`, `backup.inspect` | Screens need initial lists, status, a summary before restoring, and a two-step pairing | Overloading existing commands |
| `setting` as one row per key | Independent merging | One JSON record |
| Same-name categories and surplus 🧭 sessions repaired after merge by fixed order | Every device reaches the same result without talking | Database unique constraints, which would block a merge |
| Backup holds JSON rows, not the database file | Restore is a merge, and no plaintext temp file is needed | Copying the SQLite file |

## 9. Assumptions

- Everything in ideas section 16 and tech "Assumptions" holds unless section 8 changes it.
- Finished tasks, sessions, completions and penalties are kept forever; they are small and the planned dashboard needs them.
- A backup restored on the same device merges; it does not turn the app back to an older state.
- A revoked device keeps the copy it already has, including the diary if its owner knows the PIN. Revoking only stops future sync.
- If the owner force-stops the app in Android settings, scheduled bells are cancelled by the system; this is not covered.
- The local date is the device's current time zone; days are not recomputed after travelling.
- The default Pomodoro penalty counts days from the first launch on each device.

## 10. Risks and spikes

Run on real hardware where possible, in this order, before feature work. Each is a small throwaway app.

| Risk (unproven on this platform) | Spike to run before building (what, pass condition) | Fallback if it fails |
|---|---|---|
| Alarm with the screen off or process dead | Kotlin plugin schedules 9 alarms over 20 minutes with `setAlarmClock`, screen off, battery saver on, app swiped away; all 9 ring within 5 s on Android 10 and the newest version | Foreground service with wake lock while the timer runs, plus battery-exemption guidance |
| Windows and Android finding and trusting each other | mDNS and mutual TLS with pinned certificates over home Wi-Fi and over a phone hotspot; 100 messages both ways; connects in under 10 s; Windows Firewall prompt refused on the laptop still works by dialling out | Use the addresses from the last sync or the QR instead of mDNS |
| OCR of the two school layouts | Synthetic screenshots at 1000 and 1300 px width on both platforms; all 8 events right, times from BR-14 | Blank fields marked for review and advice to use PDF; then try `tessdata_best` |
| PDF text of the school's print view | PDFium reads positioned text of a browser-printed page on both platforms | Render the page and run OCR |
| Tesseract and PDFium inside the installers | NSIS and APK builds run OCR and PDF on clean machines without developer tools | Link Tesseract statically into the core |
| QR scanning | Android plugin and Windows webcam with `jsqr` read the real payload, under 600 bytes, in under 3 s | Shorten the payload; scan from the phone only |
| Android Keystore and screenshot blocking through the plugin | A secret survives restart and upgrade and is absent from a file copy; diary screens are black in screenshots | Encrypt the secret with a Keystore key and keep the blob in private preferences |
| Mockup in both web views | `index.html` pages at 1280 and 390 px match Chromium references by eye and within 2% of pixels | Small compatibility CSS file; never change the design |
| Drag and drop on touch | Tasks and small tasks can always be moved with the buttons; pointer-event dragging works on desktop | Keep only the move buttons on the phone, as the mockup intends |

## 11. Review log

None

## 12. Needs team

None
