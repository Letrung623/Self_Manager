# Self Manager verification map

The maintained source for verifying what a user can do in Self Manager. Read
this index, then use the matching feature file as the recipe.

## Baseline preconditions

- Start a fresh instance with `./scripts/verify.ps1 start`. It always gets a new empty data folder.
- `./scripts/verify.ps1 doctor` prints only `ok` lines.
- Close the welcome dialog: `playwright-cli -s=a click 'role=button[name="Bỏ qua"]'`.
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
| [Actually Output](./actually-output.md) | quick add, drag to a quadrant with due date | 2026-12-18 (`ao-add`, `ao-move-important`, `ao-move-cancel`) |
| [Pomodoro](./pomodoro.md) | small tasks, run and pause the timer | not yet run |
| [Diary](./diary.md) | PIN setup, write today's page, lock and unlock | not yet run |
| [Device pairing](./device-pairing.md) | QR pairing between two instances, live sync | not yet run with this skill |

Not mapped yet: Timetable (Thời khóa biểu) import, Roadmap (Lộ trình dài hạn),
Goals (Mục tiêu), backup export and restore. Backup and file import open native
Windows dialogs that CDP cannot drive. The timetable page also accepts a dropped
file (`aria-label="Thả file lịch vào đây"`), which `playwright-cli drop` may reach.
