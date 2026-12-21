# Self Manager verification map

The maintained source for verifying what a user can do in Self Manager. Read
this index, then use the matching feature file as the recipe.

## Baseline preconditions

- Start a fresh instance with `./scripts/verify.ps1 start`. It always gets a new empty data folder.
- `./scripts/verify.ps1 doctor` prints only `ok` lines.
- Close the welcome dialog: `playwright-cli -s=a click 'role=button[name="Bỏ qua"]'`.
- Before driving the diary, run `./scripts/verify.ps1 focus`. The app locks the diary when its window has been out of focus for a minute. See the Diary gotchas for the open lock bug.
- Never drive an instance that `verify.ps1` did not start. The user's installed app may be open.

## Driving conventions

- Prefer `data-id` selectors, then role + accessible name, then refs from the latest snapshot.
- All UI text is Vietnamese. Keep quoted names exactly as written, accents included.
- Wait for a node with `find` or `snapshot`, not a fixed sleep.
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
| [Actually Output](./actually-output.md) | quick add, drag to a quadrant with due date, cancel, detail, done | 2026-12-21 (all sub-features) |
| [Pomodoro](./pomodoro.md) | small tasks, run, pause and resume, tick and undo, mode | 2026-12-21 (all sub-features) |
| [Diary](./diary.md) | PIN setup, unlock, write today's page, lock, encrypted at rest | 2026-12-21 PIN setup and unlock only; write and lock blocked by the open lock bug (all sub-features last on 2026-12-19) |
| [Device pairing](./device-pairing.md) | QR pairing between two instances, live sync, revoke | 2026-12-21 (all sub-features) |
| [AI picture reading setup](./ai-reading.md) | API key save, wrong PIN, delete; scan and choose installed AI | 2026-12-21 (offline paths; real AI reads not driven) |
| [Timetable import](./timetable-import.md) | drop a file, review, activate the week | 2026-12-21 (`tkb-drop-file`, `tkb-review`, `tkb-activate`) |
| [Phone shell](./phone-shell.md) | phone layout, quick add, move sheet, swipe boards, drag to a board, tabs, diary on the sixth digit | 2026-12-21 (desktop override; Android-only parts on the emulator earlier the same day) |

Not mapped yet: Roadmap (Lộ trình dài hạn, `menu-lo-trinh`), Goals (Mục tiêu,
`menu-muc-tieu`), and the other Settings sections (Thưởng – Phạt, Thời gian làm
việc & Tên, Bảo mật Nhật ký). Backup export and restore and the `Chọn file` /
`Chọn ảnh` buttons open native Windows dialogs that CDP cannot drive.
