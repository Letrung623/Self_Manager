# Self Manager verification map

The maintained source for verifying what a user can do in Self Manager. Read
this index, then use the matching feature file as the recipe.

## Baseline preconditions

- Start a fresh instance with `./scripts/verify.ps1 start`. It always gets a new empty data folder.
- `./scripts/verify.ps1 doctor` prints only `ok` lines.
- Close the welcome dialog: `playwright-cli -s=a click 'role=button[name="Bỏ qua"]'`.
- Drive the diary (and the phone shell's diary step) on a fresh instance within 60 seconds of `start`, or run `focus` first; see the Diary gotchas.
- Never drive an instance that `verify.ps1` did not start. The user's installed app may be open.

## Driving conventions

- Prefer `data-id` selectors, then role + accessible name, then refs from the latest snapshot.
- All UI text is Vietnamese. Keep quoted names exactly as written, accents included.
- Wait for a node with `find` or `snapshot`, not a fixed sleep.
- The one exception: the app ignores clicks for 0.1 s after a desktop drag (0.4 s on the phone). In `run-code`, wait 200 ms (500 ms) after a drop.
- After every mutation, read the stored row with `verify.ps1 db`.

## Proof and skip reporting

- Save artifacts in `target/verify-evidence/<feature>/`: an ARIA snapshot, a screenshot and the DB rows.
- Record the feature ID and the entry point used with each artifact.
- If a path cannot be reached, report the command you tried and the precondition that was missing.
  Do not report it as verified through another path.

## Feature entry contract

Each file has an H1, one paragraph, then exactly these H2s:
`Sub-features`, `How to get to it (user POV)`, `Driving it with playwright-cli`, `Gotchas`.
Keep implementation details out. Name only user paths, handles, state, commands and proof.

## Features

| Feature | Covers | Last proven end to end |
| --- | --- | --- |
| [Actually Output](./actually-output.md) | quick add, drag to a quadrant with due date, cancel, detail, note on hover, done, restore, delete, penalty | 2027-01-01 (all; the restore into Deadline after days have passed is covered by a UI test) |
| [Pomodoro](./pomodoro.md) | small tasks, run, pause and resume, back to phase start, durations, reorder, tick and undo, mode, new day | 2027-01-01 (all but the new day, last proven 2026-12-23 by editing the test database; `focus_session` needs a real phase end, not driven) |
| [Diary](./diary.md) | PIN setup, write today's page, lock, wrong PIN, unlock, lock on leaving the page, recovery code, encrypted at rest, past pages, new day, erase, merge of two diaries | 2027-01-01 (all but the last three, the past page seeded; the new day is covered by a UI test, erase and merge not driven) |
| [Notes](./notes.md) | create, write Markdown, tick, undo and redo, headings, bold, pictures, delete, colour, sync, both edited offline, floating window (no taskbar button, seen with Win+D), `.md` folder both ways, home screen widgets | 2027-01-01 (write, tick, undo and redo, code, fold, colour, delete, float with restart); 2026-12-31 (pin; undo buttons and widget text on the emulator); 2026-12-30 (Win+D); 2026-12-28 (sync, both kept, image, folder; a real phone and Vietnamese IME input not driven) |
| [Device pairing](./device-pairing.md) | rename, QR pairing between two instances, live sync, one-sided revoke | 2027-01-01 (all sub-features) |
| [AI picture reading setup](./ai-reading.md) | API key save and change, model, wrong PIN, delete; scan and choose installed AI | 2027-01-01 (save, wrong PIN, delete, scan, choose; real AI reads not driven); 2026-12-31 (change key, model) |
| [Timetable import](./timetable-import.md) | drop a file, review, activate the week, route back to import, events by hand at any hour, reopen, highlight a subject | 2027-01-01 (all but `tkb-reopen`, which showed the wrong timetable in the app on this date) |
| [Phone shell](./phone-shell.md) | phone layout, quick add, move sheet, swipe boards, drag to a board and a place in it, keep a pushed task, tabs, diary on the sixth digit; Android widgets, background sync, self-update | 2027-01-01 (add, move, drag, hold, keep, task row, delete, swipe, pull, tabs, diary, with touch events); 2026-12-31 (order); 2026-12-30 (all that the desktop override reaches); 2026-12-28 (desktop override, all but `ph-order`, `ph-delete` and `ph-pull`); 2026-12-25 (on the emulator the small widget and the background sync switch); 2026-12-21 (large widget, sync with the screen off, Android self-update) |
| [AI apps (MCP)](./ai-apps.md) | tools through the real bridge, refusals, timetable edits, auto-connect, dialog requests | 2027-01-01 (tools, refusals, timetable, dialog request, auto-connect of Claude Code); 2026-12-28 (all sub-features; native pickers after a dialog request not driven) |
| [Own look](./theme.md) | samples, AI design, manual pickers, pictures, versions, import, reset | 2027-01-01 (samples, versions, reset); 2026-12-28 (samples, both devices, picture, versions, reset); 2026-12-25 (import); 2026-12-23 (`theme-ai`); the native export dialog not driven |
| [Reminders](./reminders.md) | switches and minutes, deadline and event notifications, tray on close, start with Windows, Android alarms | 2027-01-01 (minutes, deadline and event notifications in the log, tray on close, maximized when started by Windows); 2026-12-31 (switch); 2026-12-25 (Android alarms); toast on screen, autostart and alarms after a reboot not driven |
| [App update (Windows)](./app-update.md) | background download, notice, later, Settings, refusal while Pomodoro runs, switch off | 2027-01-01 (all but the installer itself, 0.6.7 offered 0.6.8); 2026-12-25 (all but the installer itself, last proven 2026-12-24 with a separately named test app) |
| [Data copies](./data-copies.md) | nothing asked of a new user, offer after a loss, restore, a restore that fails, decline | 2027-01-01 (all but a restore that fails); 2026-12-31 (a restore that fails) |
| [Backup](./backup.md) | save to Downloads, refused passwords, restore | 2027-01-01 (save and refusals); 2026-12-25 (restore, emulator only) |

Not mapped yet: Roadmap (Lộ trình dài hạn, `menu-lo-trinh`), Goals (Mục tiêu,
`menu-muc-tieu`), and the other Settings sections (Thưởng – Phạt, Thời gian làm
việc & Tên, Bảo mật Nhật ký). Restoring a backup on Windows and the
`Chọn file` / `Chọn ảnh` buttons open native Windows dialogs that CDP cannot drive.
