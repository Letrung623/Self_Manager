# Pomodoro

A focus timer with prep, work and rest phases, four sessions a day, and a list
of small tasks to tick off while it runs. The timer keeps going when the window
is closed to the tray.

## Sub-features

- `pomo-add-small` adds a small task to the list.
- `pomo-run` starts the timer, and the ring counts down.
- `pomo-pause` pauses the timer; `Chạy` resumes it.
- `pomo-tick` ticks a small task done; `nut-undo` brings it back.
- `pomo-mode` switches between continuous (`Liền mạch`) and stepwise (`Ngắt quãng`) mode.

## How to get to it (user POV)

- Choose `Pomodoro` in the sidebar (`[data-id=menu-pomodoro]`).
- Choose the `⏱ N/4 phiên` chip in the page header (`[data-id=chip-dem-pomo]`). It reads `0/4` before any session today.

## Driving it with playwright-cli

Preconditions:

- Fresh instance `a`, doctor all `ok`, welcome dialog closed, Pomodoro page open.

- **Add a small task.** Run `playwright-cli -s=a fill '[data-id=o-them-viec-nho]' 'Viết mục 3.3'`, then `playwright-cli -s=a press Enter`.
  Result: `[data-id=danh-sach-viec-nho]` holds a `group` with the text `Viết mục 3.3`.
  `verify.ps1 db "select title, repeats_daily from small_task where deleted_at is null"` returns that row.
- **Run.** Run `playwright-cli -s=a click '[data-id=nut-chay]'`.
  Result: `[data-id=nut-chay]` becomes disabled and `[data-id=nut-tam-dung]` enabled.
  `verify.ps1 db "select status, phase, cycle from timer_state"` returns `running`, `prep`, `1` (the prep phase is 10 minutes by default).
- **Pause.** Run `playwright-cli -s=a click '[data-id=nut-tam-dung]'`.
  Result: the ring label reads `đang tạm dừng`, `nut-tam-dung` is disabled, and the DB row has `status: "paused"`.
- **Resume.** Click `[data-id=nut-chay]` again; the row is `running`. Pause again so no phase end rings.
- **Tick done.** Run `playwright-cli -s=a check '[data-id=danh-sach-viec-nho] [role=group] input[type=checkbox]'`.
  Result: the row gets the class `da-xong` and `[data-id=nut-undo]` becomes enabled.
  `verify.ps1 db "select count(*) as done from daily_completion where deleted_at is null"` returns `1`.
- **Undo.** Click `[data-id=nut-undo]`. The same query returns `0`.
- **Mode.** Run `playwright-cli -s=a click '[data-id=chon-che-do] label:has-text("Ngắt quãng")'`.
  Result: the hint reads `Hết mỗi vòng thì dừng, chọn việc tiếp rồi bấm Chạy.` Click the `Liền mạch` label to switch back.
- **Proof.** Snapshot `[data-id=trang-pomodoro]` into `target/verify-evidence/pomodoro/` and save the `small_task`, `daily_completion` and `timer_state` rows.

## Gotchas

- `check '[data-id=che-do-ngat-quang]'` times out: the radio input itself is hidden. Click its label instead.
- Done is stored in `daily_completion` (one row per task per day), not in `small_task`.
- Phase lengths are in minutes (`tl-chuan-bi`, `tl-lam`, `tl-nghi`). Do not wait for a real phase to end. Prove the state change, not the full countdown.
- A phase end plays the app's own bell sound through Windows and shows a notification. It is audible on the test machine.
- `timer_state` is a single row (`id = 1`). Read it again after each action. Do not cache it.
- `Quay lại` (`nut-quay-lai`) also leaves the timer `paused`.
