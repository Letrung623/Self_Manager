# WebNOcode_tech.md — Self Manager

Installed, local-first app for Windows and Android. No server, account, cloud or telemetry. The stack is locked by the owner (`WebNOcode_ideas.md` section 16). Do not introduce FastAPI, PostgreSQL, Docker, JWT, HTTP APIs or any hosted service.

IDs: BR-, UC-, AC-, S- (screens) and C- (commands) are those of `WebNOcode_ideas.md`, which holds exact formulas, messages and Given/When/Then text. This file does not redefine them. Tests are named by AC ID. Criteria marked `P-xx` are added here.

## Stack

Versions checked 16/12/2026. Pin exact versions in lockfiles.

### Frontend
- Tauri 2.13 (not the 3.0 alpha) — one shell producing the Windows installer and Android APK from the same UI
- Svelte 5.61 + Vite 8.4 (`@sveltejs/vite-plugin-svelte` 7.3), plain SPA without SvelteKit — no server rendering or file routing needed
- TypeScript 6.x, not 7.0 — `svelte-check` 4.8 accepts 5, 6 or ≥7.1
- Existing `WebNOcode_FE/base.css` and HTML structure, split into Svelte components with `data-id` attributes kept — the owner requires the drawn design unchanged; no CSS framework or UI kit
- `@fontsource/be-vietnam-pro` 5.3 — bundled font, replaces the Google Fonts link
- `jsqr` 1.4 for webcam QR on Windows; `@tauri-apps/plugin-barcode-scanner` 2.5 on Android

### Backend
In-process Rust core, no network API.
- Rust stable (1.100 or later), Cargo workspace with two crates: `core` (rules, storage, crypto, import, sync; no Tauri dependency; clock and random source injected) and `app` (Tauri commands, windows, platform adapters)
- `tokio` 1.x — async runtime
- `chacha20poly1305` 0.11 (XChaCha20-Poly1305) and `argon2` 0.6 (Argon2id) — diary and backup encryption; no hand-written cryptography
- `uhlc` 0.9 (used under Apache-2.0) — hybrid logical clock for merging
- `rustls` 0.23 + `rcgen` 0.14 — mutually authenticated TLS 1.3 with self-signed certificates pinned through the QR
- `mdns-sd` 0.23 — discovery on the local network
- `qrcode` 0.15 — pairing QR
- `calamine` 0.40 (xlsx), `csv`, `icalendar` 0.17 — timetable files
- `pdfium-render` 0.9 with a bundled PDFium library — positioned PDF text, and page images for OCR
- Tesseract 5.5 with bundled `vie` data from `tessdata_fast` — offline OCR: bundled `tesseract.exe` as a Tauri sidecar on Windows; Tesseract4Android 4.9 through the Kotlin plugin on Android
- `keyring` 4.2 (Windows Credential Manager) — device secrets on Windows
- One local Tauri plugin in Kotlin — Android only: exact alarm and notification, timer foreground service, Keystore-protected secrets, multicast lock, OCR bridge, screenshot blocking, system settings links
- `@tauri-apps/plugin-dialog` 2.9, `@tauri-apps/plugin-notification` 2.8, `tauri-plugin-single-instance` 2.5 — native pickers, Windows notification, one running copy
- Targets: Windows 10+ x64, NSIS per-user installer, not code-signed; Android 10+ (minSdk 29), arm64-v8a and x86_64 (emulator), APK signed with one permanent self-generated key kept outside the repository

### Database
- SQLite through `sqlx` 0.9 (bundled SQLite, WAL mode, foreign keys on), one file in the app's private data directory
- Schema owned by plain-SQL migration files run by `sqlx` at start; no ORM; a failed migration leaves the old database untouched
- Only the Rust core opens the database; the UI never does

### Contract
- The Tauri command list C-00 to C-46 (ideas section 10) is the only boundary between UI and core. /webnocode-designsystem writes it first as JSON Schema 2020-12 in `WebNOcode_DesignSystem.commands.json` (inputs, outputs, typed errors, events); that file replaces the OpenAPI file
- Rust types derive TypeScript types through `ts-rs` 12; CI fails if generated files differ from the committed ones
- Contract tests call every command handler and validate inputs, outputs and errors against the schema (`jsonschema` crate)
- Core-to-UI events: data changed, timer phase ended, day changed, penalty created, sync status changed
- Device-to-device contract: versioned, length-prefixed messages over TLS behind a `SyncTransport` trait, also specified by /webnocode-designsystem
- Platform contract: traits `Alarm`, `Secrets`, `Discovery`, `Ocr`, `Qr`, `Files`, each with a fake for tests

### Tests
- `cargo test` + `proptest` 1.12 (merge convergence, rollover, placement); Vitest 5 (components); Playwright 1.66 (UI with a fake command layer, desktop and phone widths, visual comparison with the mockup); WebdriverIO 10 + `tauri-driver` (Windows end to end); Gradle instrumented tests with UiAutomator on an emulator (Android)

## Modules
- None. Every catalog module adds a server-side part, and this app has no server. Alarms, file reading and live updates are local features covered by the stack above.

## Features

Common permission rule for every feature: the owner at the device may do everything below; a paired device changes data only through F-018; anything else has no access. Every command checks its inputs in the core, whatever the UI already checked.

### F-001 Capture and place tasks (UC-01)
- Routes: S-01, dialog `o-chon-han`; C-00, C-01, C-03
- Data: task
- Permissions: owner → create, read, update
- Acceptance:
  - [ ] AC-01 Moving an inbox task to Quan trọng with a valid due stores quadrant and due, and updates counts
  - [ ] AC-02 Cancelling, or a due in the past, leaves the task in the inbox
  - [ ] AC-03 A due within 72 h lands the task in Deadline
  - [ ] P-01 C-03 to `important` or `minor` without a due returns VALIDATION even when called without the dialog

### F-002 Task details (UC-02)
- Routes: S-01, dialog `o-chi-tiet-viec` with the added field "Nhờ ai"; C-02, C-07
- Data: task
- Permissions: owner → read, update, delete (soft)
- Acceptance:
  - [ ] AC-11 A mandatory due cannot be cleared; link, note, reward and penalty persist and show 🎁 ⚡
  - [ ] AC-12 Deleting an overdue task keeps its pending penalty
  - [ ] P-02 Only `http://` and `https://` links open the system browser; any other text is never executed or opened

### F-003 Complete and restore tasks (UC-03)
- Routes: S-01 `khu-da-xong`; C-04, C-05
- Data: task
- Permissions: owner → read, update
- Acceptance:
  - [ ] AC-13 Ticking moves the task to "Những việc đã xong"; "Hoàn lại" returns it to its quadrant
  - [ ] AC-14 Restoring after the due has passed puts it in Deadline as overdue

### F-004 Auto-push, overdue and penalties (UC-04)
- Routes: S-01 `dai-dang-chiu-phat`, popup `o-phat-kich-hoat`; C-00, C-06
- Data: task, penalty_event, settings
- Permissions: system → create, void; owner → read, serve; nobody → delete
- Acceptance:
  - [ ] AC-04 A task moves to Deadline exactly 72 h before its due, not a minute earlier
  - [ ] AC-05 Delegated tasks never move and are never overdue
  - [ ] AC-06 Overdue begins one second after the due time
  - [ ] AC-07 Default and own penalties both fire
  - [ ] AC-08 Each fires at most once per task
  - [ ] AC-09 "Để sau" keeps the banner; "Đã chịu phạt" clears it
  - [ ] AC-10 A due passed while the app was closed is handled at next start; no penalty text means no penalty
  - [ ] AC-52 After sync, a penalty for a task finished on time is voided
  - [ ] P-03 No command deletes a penalty_event; C-06 on a served or voided one returns CONFLICT

### F-005 Daily small tasks (UC-05)
- Routes: S-02, dialog `o-viec-nho`; C-08 to C-12
- Data: small_task, daily_completion
- Permissions: owner → create, read, update, delete (soft)
- Acceptance:
  - [ ] AC-18 Undo reverts this device's ticks of today in reverse order, then is disabled
  - [ ] AC-24 Ticking the last open item announces the default reward; the session counter may show 5/4

### F-006 Pomodoro timer (UC-06)
- Routes: S-02 `khu-dong-ho`, S-00 `chip-dem-pomo`; C-13, C-40
- Data: timer_state (device only), focus_session, settings
- Permissions: owner → start, pause, reset; system → create focus_session; timer_state is never synced
- Acceptance:
  - [ ] AC-19 A continuous run with defaults gives 9 bells, 4 sessions, 100 minutes, then idle, and ticks nothing
  - [ ] AC-20 Stepwise stops after each work and rest, and does not repeat prep
  - [ ] AC-21 "Quay lại" at 24:59 records no session
  - [ ] AC-22 The Android alarm sounds within 5 s with the screen off or the process killed by the system
  - [ ] AC-23 "Đang làm" stays on the first unticked small task
  - [ ] P-04 On Windows, closing the window while the timer runs keeps it in the tray and the bell still rings

### F-007 Day rollover and daily penalty (UC-07)
- Routes: none (system); effects on S-01, S-02, S-09
- Data: small_task, daily_completion, penalty_event
- Permissions: system only
- Acceptance:
  - [ ] AC-15 Rollover keeps unfinished items, resets finished repeating ones without duplicates, archives the rest
  - [ ] AC-16 One default penalty when something is unticked at 00:00; none for an empty or finished list
  - [ ] AC-17 Each midnight missed while closed is evaluated once
  - [ ] P-05 Processing the same date twice, or on two devices that then sync, yields no duplicate penalty

### F-008 Import a timetable (UC-08)
- Routes: S-03 → S-04; C-14
- Data: timetable, event, category
- Permissions: owner → create
- Acceptance:
  - [ ] AC-28 PDF and screenshot of both school layouts give the 8 expected events, marked for review, with no network request
  - [ ] AC-29 An image without a timetable creates nothing; an imported overlap blocks "Xong"
  - [ ] AC-30 `.ics`, `.xlsx` and `.csv` rows match, unreadable rows are reported
  - [ ] P-06 Files over 20 MB, or whose content does not match the extension, return UNSUPPORTED; temporary files are removed after import

### F-009 Edit events and categories (UC-09)
- Routes: S-04, dialogs `o-su-kien`, `o-danh-muc`; C-17 to C-20
- Data: event, category, roadmap_item
- Permissions: owner → create, read, update, delete; a category in use → no delete
- Acceptance:
  - [ ] AC-25 Touching events are accepted; overlaps and times outside a day part are refused
  - [ ] AC-26 Events across midnight are valid only with night enabled
  - [ ] AC-36 A fixed event saved over a 🧭 event moves the 🧭 event and reports it
  - [ ] AC-37 A category in use cannot be deleted

### F-010 Several timetables (UC-10)
- Routes: S-13 (no mockup yet); C-15, C-16
- Data: timetable, event, settings
- Permissions: owner → create, read, rename, activate, delete; the active one → no delete
- Acceptance:
  - [ ] AC-31 Old timetables stay unchanged and can be reopened; leaving S-03 changes nothing
  - [ ] AC-35 Activating a new timetable places roadmap sessions there only

### F-011 Week view (UC-11)
- Routes: S-05; C-21
- Data: timetable, event, category
- Permissions: owner → read only
- Acceptance:
  - [ ] AC-27 Empty day parts collapse, blocks match real times, and the page cannot edit anything

### F-012 Roadmap placement (UC-12)
- Routes: S-06, dialog `o-them-lo-trinh`; C-22 to C-24
- Data: roadmap_item, event, category
- Permissions: owner → create, read, update, delete; system → create and move 🧭 events
- Acceptance:
  - [ ] AC-32 Priority 3 gives 3 sessions on 3 weekdays, each inside one day part
  - [ ] AC-33 With only 2 gaps, 2 are placed and 1 is reported missing
  - [ ] AC-34 With no gap, "Lịch của bạn đã full" and the item is kept
  - [ ] AC-38 19h50 fixed plus 12h roadmap leaves 49h15
  - [ ] P-07 For any generated timetable, placement never overlaps, leaves a day part, or moves a fixed event (property test)

### F-013 Goals (UC-13)
- Routes: S-07, dialog `o-them-muc-tieu`; C-25 to C-29
- Data: goal, task, roadmap_item
- Permissions: owner → create, read, update, delete (cascade)
- Acceptance:
  - [ ] AC-39 Progress is ticked/total week goals, and parents are never ticked automatically
  - [ ] AC-40 "→ Actually Output" makes one task; finishing it does not tick the goal
  - [ ] AC-41 Deleting a year goal removes all descendants
  - [ ] P-08 A goal whose parent has the wrong level returns VALIDATION

### F-014 Write the diary (UC-14)
- Routes: S-14 (no mockup yet), S-08, S-09; C-30 to C-32, C-36
- Data: diary_entry, diary_keys
- Permissions: owner with PIN → read, write; locked → nothing
- Acceptance:
  - [ ] AC-42 Plaintext is never on disk, and the PIN is required after leaving or 60 s in background
  - [ ] AC-43 The fifth wrong PIN starts a 30 s wait that survives restart and then doubles
  - [ ] AC-44 Text written across midnight stays on the date it was opened on
  - [ ] P-09 While locked, C-35, C-36 and C-37 return LOCKED

### F-015 Review the diary (UC-15)
- Routes: S-09 to S-11; C-35 to C-37
- Data: diary_entry
- Permissions: owner with the diary unlocked → read, update
- Acceptance:
  - [ ] AC-45 Old pages open read-only; Hủy discards, Lưu stores
  - [ ] P-10 C-36 with a future date returns VALIDATION

### F-016 Diary security (UC-16)
- Routes: S-12, S-08, dialogs `o-doi-pin`, `o-ma-khoi-phuc`, `o-dung-ma-khoi-phuc`; C-33, C-34
- Data: diary_keys, diary_entry
- Permissions: owner with current PIN → change PIN, new code; with recovery code → new PIN; exact phrase → erase
- Acceptance:
  - [ ] AC-46 A recovery code opens everything and sets a new PIN; a newer code invalidates it
  - [ ] AC-47 Erase works only with the exact phrase
  - [ ] AC-48 Copied data files cannot be decrypted without the device's key store, even with the right PIN

### F-017 Pair devices (UC-17)
- Routes: S-12, dialog `o-quet-qr`; C-41 to C-44
- Data: paired_device, diary_keys
- Permissions: owner at both devices → pair; owner at either → revoke
- Acceptance:
  - [ ] AC-53 Unpaired, expired or revoked peers are refused and receive no data
  - [ ] AC-56 When both have diaries, all pages open with the QR device's PIN; cancelling changes nothing
  - [ ] P-11 A pairing token works once; its reuse is refused

### F-018 Sync on the local network (UC-18)
- Routes: S-00 status; C-44; device protocol
- Data: all synced entities of ideas section 4
- Permissions: mutually authenticated paired device → read, merge; diary pages travel as ciphertext only
- Acceptance:
  - [ ] AC-49 Two devices end with identical data, including the diary, under one PIN
  - [ ] AC-50 Changes to different fields both survive; for the same field the later wins
  - [ ] AC-51 Two edits of one diary date are both kept, identically on both devices
  - [ ] AC-54 No external host is contacted and LAN traffic holds no plaintext
  - [ ] AC-55 An interrupted sync converges later; an incompatible version applies nothing
  - [ ] P-12 Any order and repetition of change batches between 3 devices converges to the same state (property test)

### F-019 Backup and restore (UC-19)
- Routes: S-15 (no mockup yet); C-45, C-46
- Data: all synced entities, diary ciphertext, recovery wrap
- Permissions: owner with the backup password → export, restore
- Acceptance:
  - [ ] AC-57 A fresh install gets everything back, and the diary opens with the recovery code
  - [ ] AC-58 A wrong password or damaged file changes nothing; newer local data is kept
  - [ ] P-13 The file contains no pair secret, PIN wrap or device trust list

### F-020 Settings, first launch and app shell (UC-20)
- Routes: S-00, S-12, S-16 (no mockup yet); C-40
- Data: settings
- Permissions: owner → read, update
- Acceptance:
  - [ ] AC-59 Turning night off keeps existing night events and places no new one
  - [ ] AC-60 A fresh offline install works on every page, without sample data, with the bundled font
  - [ ] AC-61 Technical logs hold no titles, notes, diary text, PIN, codes or keys
  - [ ] P-14 The webview loads only bundled files: a strict content security policy blocks remote scripts, styles, fonts and requests
  - [ ] P-15 Installing a newer version over an older one keeps all data on both platforms

## Entities
- task — a verifiable output placed in a quadrant or the inbox
- penalty_event — one triggered penalty and whether it was served
- small_task — an item in the daily Pomodoro list
- daily_completion — a small task ticked on a date
- focus_session — one finished work phase
- timer_state — the current timer on this device, never synced
- timetable — a saved weekly timetable; one is active
- category — a named, coloured kind of event
- event — a block in a timetable: fixed, imported or auto-placed
- roadmap_item — long-term work needing 1 to 3 sessions a week
- goal — a year, quarter or week goal
- diary_entry — the encrypted page of one date
- diary_keys — wrapped copies of the diary key
- settings — the owner's preferences and default reward and penalties
- paired_device — a trusted device, local to each device

## Roles
- Owner: the one person using the installation; full control, with the diary behind a PIN
- Paired device: another device of the same owner; merges synced data, never sees decrypted diary text over the network
- System: rules run by the app itself (auto-push, penalties, rollover, placement)

## Assumptions
- Device secrets on Windows use Credential Manager, which is protected by DPAPI; this satisfies BR-17.
- `USE_EXACT_ALARM` is declared for Android 13 and later, `SCHEDULE_EXACT_ALARM` for 12. Google Play limits the first to alarm and calendar style apps; the APK is given out directly, so this does not apply now.
- The Android app declares the `INTERNET` permission because local sockets need it; AC-54 proves no outside host is contacted.
- The Windows installer fetches WebView2 from Microsoft only if the PC lacks it; the app itself needs no internet.
- Bundled OCR and PDF libraries make the installers larger; no size limit was given.
- Spikes come before feature work, in this order: (1) Android exact alarm with the screen off, (2) discovery and TLS between Windows and Android, including over a phone hotspot, (3) OCR of both school layouts on both platforms, (4) QR scan on both, (5) sidecar and PDFium in the installers. Fallbacks are in ideas section 17; if the Tesseract sidecar fails, link Tesseract into the core as a static library.

## Proposed (needs approval)
- Add a `local-app` module to the webnocode-tech catalog (when: installed on the user's devices, no server; adds: Tauri + Rust core + SQLite, command contract instead of OpenAPI), so that later apps of this kind need no manual override. It does not block this project.

## Needs team
None
