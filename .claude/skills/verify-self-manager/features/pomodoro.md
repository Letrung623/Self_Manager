# Pomodoro

A focus timer with prep, work and rest phases, four sessions a day, and a list
of small tasks to tick off while it runs. Closing the window while the timer runs
hides it to the tray and the timer keeps going; closing it while paused or idle quits the app.

## Sub-features

- `pomo-add-small` adds a small task to the list.
- `pomo-run` starts the timer, and the ring counts down.
- `pomo-pause` pauses the timer; `Chạy` resumes it.
- `pomo-reorder` changes the order of the small tasks; the first open one is the current task (`[data-id=viec-dang-lam]`).
- `pomo-new-day` puts a paused or waiting timer from an earlier day back to `idle`, so the next run starts with prep.
- `pomo-tick` ticks a small task done; `nut-undo` brings it back.
- `pomo-mode` switches between continuous (`Liền mạch`) and stepwise (`Ngắt quãng`) mode.
- `pomo-durations` edits the phase lengths in minutes and rejects values out of range.
- `pomo-reset-phase` (`↺ Quay lại`) refills the current phase and pauses the timer.

## How to get to it (user POV)

- Choose `Pomodoro` in the sidebar (`[data-id=menu-pomodoro]`).
- Choose the `⏱ N/4 phiên` chip in the page header (`[data-id=chip-dem-pomo]`). It reads `0/4` before any session today.

## Driving it with playwright-cli

Preconditions:

- Fresh instance `a`, doctor all `ok`, welcome dialog closed, Pomodoro page open.

- **Add a small task.** Run `playwright-cli -s=a fill '[data-id=o-them-viec-nho]' 'Viết mục 3.3'`, then `playwright-cli -s=a press Enter`.
  Result: `[data-id=danh-sach-viec-nho]` holds a `group` with the text `Viết mục 3.3`.
  `verify.ps1 db "select title, repeats_daily from small_task where deleted_at is null"` returns that row.
- **Reorder.** Add a second small task `B1`, then `playwright-cli -s=a drag '[data-id=danh-sach-viec-nho] [role=group]:has-text("B1")' '[data-id=danh-sach-viec-nho] [role=group]:has-text("Viết mục")'`.
  Result: `[data-id=viec-dang-lam]` reads `Đang làm B1`.
- **Run.** Run `playwright-cli -s=a click '[data-id=nut-chay]'`.
  Result: `[data-id=nut-chay]` becomes disabled and `[data-id=nut-tam-dung]` enabled.
  `verify.ps1 db "select status, phase, cycle from timer_state"` returns `running`, `prep`, `1` (the prep phase is 10 minutes by default).
- **Pause.** Run `playwright-cli -s=a click '[data-id=nut-tam-dung]'`.
  Result: the ring label reads `đang tạm dừng`, `nut-tam-dung` is disabled, and the DB row has `status: "paused"`.
- **Resume.** Click `[data-id=nut-chay]` again; the row is `running`.
- **Back to the start of the phase.** Click `[data-id=nut-quay-lai]`.
  Result: toast `Đã quay lại đầu phiên`; `verify.ps1 db "select status, remaining_ms = phase_total_ms as is_full from timer_state"` returns `paused`, `1`. It stays paused, so no phase end rings.
- **Tick done.** Run `playwright-cli -s=a check '[data-id=danh-sach-viec-nho] [role=group] input[type=checkbox]'`.
  Result: the row gets the class `da-xong` and `[data-id=nut-undo]` becomes enabled.
  `verify.ps1 db "select count(*) as done from daily_completion where deleted_at is null"` returns `1`.
- **Undo.** Click `[data-id=nut-undo]`. The same query returns `0`.
- **Mode.** Run `playwright-cli -s=a click '[data-id=chon-che-do] label:has-text("Ngắt quãng")'`.
  Result: the hint reads `Hết mỗi vòng thì dừng, chọn việc tiếp rồi bấm Chạy.`
  `verify.ps1 db "select (select json_extract(value,'$') from setting where id='timer_mode') as setting_mode, mode from timer_state"` returns `stepwise` twice.
  Click the `Liền mạch` label to switch back (hint `Tự chạy 4 phiên theo thứ tự danh sách, tự đổ chuông.`).
- **Duration out of range.** Run `playwright-cli -s=a fill '[data-id=tl-chuan-bi]' '61'`, then `press Enter`.
  Result: toast `Thời gian chuẩn bị phải từ 0 đến 60 phút`, and the input goes back to `10`. Ranges: prep 0–60, work 1–180, rest 1–60.
- **Proof.** Snapshot `[data-id=trang-pomodoro]` into `target/verify-evidence/pomodoro/` and save the `small_task`, `daily_completion` and `timer_state` rows.

## Gotchas

- `check '[data-id=che-do-ngat-quang]'` times out: the radio input itself is hidden. Click its label instead.
- Done is stored in `daily_completion` (one row per task per day), not in `small_task`.
- Phase lengths are in minutes (`tl-chuan-bi`, `tl-lam`, `tl-nghi`). Do not wait for a real phase to end. Prove the state change, not the full countdown.
- A phase end plays the app's own bell sound through Windows and shows a notification. It is audible on the test machine.
- `timer_state` is a single row (`id = 1`). Its `day` is the local date the timer last belonged to; the new-day reset compares it with today. Read it again after each action. Do not cache it.
- `Quay lại` (`nut-quay-lai`) leaves the timer `paused` and is disabled while the timer is `idle`.
- Stepwise mode stops in `waiting` after each rest (ring label `chờ bấm Chạy`); `Chạy` resumes it. After the fourth rest the timer returns to `idle`. Reaching these needs a real phase end.
- The `↑` `↓` buttons of a small task show only in a window of 900 px or less. On a wide window drag the row.
- The new-day reset cannot be reached by clicking alone. It needs a real midnight or an older `timer_state.day` in the test database; the core test `a_new_day_starts_with_preparation_again` covers the rule.
- The small-task rows and their checkboxes have no accessible names. Use the CSS selectors above.
- A small task's `…` button opens its options dialog `[data-id=o-viec-nho]` (rename, `vn-cong-tac-lap` repeat daily, reward, penalty, `vn-xoa` delete).
