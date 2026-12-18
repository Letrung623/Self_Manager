# Pomodoro

A focus timer with prep, work and rest phases, four sessions a day, and a list
of small tasks to tick off while it runs. The timer keeps going when the window
is closed to the tray.

## Sub-features

- `pomo-add-small` adds a small task to the list.
- `pomo-run` starts the timer, and the ring counts down.
- `pomo-pause` pauses and resumes the timer.
- `pomo-tick` ticks a small task done; `nut-undo` brings it back.
- `pomo-mode` switches between continuous (`che-do-lien-mach`) and stepwise (`che-do-ngat-quang`) mode.

## How to get to it (user POV)

- Choose `Pomodoro` in the sidebar (`[data-id=menu-pomodoro]`).
- Choose the `⏱ 0/4 phiên` chip in the page header (`[data-id=chip-dem-pomo]`).

## Driving it with playwright-cli

Preconditions:

- Fresh instance `a`, doctor all `ok`, welcome dialog closed, Pomodoro page open.

- **Add a small task.** Run `playwright-cli -s=a fill '[data-id=o-them-viec-nho]' 'Viết mục 3.3'`, then `playwright-cli -s=a press Enter`.
  Result: `[data-id=danh-sach-viec-nho]` holds a `group` with the text `Viết mục 3.3`.
  `verify.ps1 db "select title, repeats_daily from small_task where deleted_at is null"` returns that row.
- **Run.** Run `playwright-cli -s=a click '[data-id=nut-chay]'`.
  Result: `[data-id=nut-chay]` becomes disabled and `[data-id=nut-tam-dung]` becomes enabled.
  `verify.ps1 db "select status, phase, cycle from timer_state"` returns `status: "running"`.
- **Pause.** Run `playwright-cli -s=a click '[data-id=nut-tam-dung]'`.
  Result: the clock label reads `đang tạm dừng` and the DB row has `status: "paused"`.
- **Tick done.** Run `playwright-cli -s=a check '[data-id=danh-sach-viec-nho] [role=group] input[type=checkbox]'`.
  Result: the row gets the done style, and `[data-id=nut-undo]` becomes enabled.
- **Proof.** Snapshot `[data-id=trang-pomodoro]` and take a screenshot into `target/verify-evidence/pomodoro/`. Save the `small_task` and `timer_state` rows.

## Gotchas

- Not yet run end to end with this skill. Fix this file on the first run.
- Phase lengths are in minutes (`tl-chuan-bi`, `tl-lam`, `tl-nghi`). Do not wait for a real phase to end. Prove the state change, not the full countdown.
- A phase end rings the Windows bell and shows a notification. It is audible on the test machine.
- `timer_state` is a single row (`id = 1`). Read it again after each action. Do not cache it.
