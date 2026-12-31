# Pomodoro

A focus timer of work and rest rounds, four sessions a day, a separate prep timer, and a list
of small tasks to tick off while it runs. Closing the window while the timer runs
hides it to the tray and the timer keeps going; closing it while paused or idle does the same,
or quits the app when `Chạy ngầm và tự mở cùng Windows` is off and no floating note is open ([Reminders](./reminders.md)).

## Sub-features

- `pomo-add-small` adds a small task to the list, with Enter or `[data-id=nut-them-viec-nho]`.
- `pomo-delete-small` deletes one: `…` on its row, `[data-id=vn-xoa]`, then `Xóa` in `[data-id=o-xac-nhan]`.
- `pomo-run` starts the timer, and the ring counts down.
- `pomo-part` picks which timer `Chạy` runs: `Chuẩn bị` or `Làm + Nghỉ`; it asks first when a phase is in progress.
- `pomo-pause` pauses the timer; `Chạy` resumes it.
- `pomo-reorder` changes the order of the small tasks; the first open one is the current task (`[data-id=viec-dang-lam]`).
- `pomo-new-day` puts a paused or waiting timer from an earlier day back to `idle`, so the next run starts with the first work phase.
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
  `verify.ps1 db "select status, phase, cycle from timer_state"` returns `running`, `work`, `1` (never `prep`; the work phase is 25 minutes by default).
- **Pause.** Run `playwright-cli -s=a click '[data-id=nut-tam-dung]'`.
  Result: the ring label reads `đang tạm dừng`, `nut-tam-dung` is disabled, and the DB row has `status: "paused"`.
- **Resume.** Click `[data-id=nut-chay]` again; the row is `running`.
- **Back to the start of the phase.** Click `[data-id=nut-quay-lai]`.
  Result: toast `Đã quay lại đầu phiên`; `verify.ps1 db "select status, remaining_ms = phase_total_ms as is_full from timer_state"` returns `paused`, `1`. It stays paused, so no phase end rings.
- **Pick the prep timer.** Click `[data-id=nut-chay]` first: right after `Quay lại` the first work phase is full, which counts as not started, so the switch happens at once with no dialog.
  With the timer running, run `playwright-cli -s=a click 'label:has([data-id=phan-chuan-bi])'`.
  Result: the dialog `[data-id=o-xac-nhan]` reads `Bỏ phần đang chạy?` and `[data-id=phan-lam-nghi]` is still checked. `Hủy` closes it and changes nothing.
  Click the label again, then `Bỏ và chuyển`. The ring reads `Chuẩn bị` and `10:00`, `[data-id=chon-che-do]` is gone, and `nut-quay-lai` is disabled.
  `verify.ps1 db "select status, phase, cycle from timer_state"` returns `waiting`, `prep`, `1`, and `focus_session` has no new row.
  `Chạy` then gives `running`, `prep`.
- **Back to work and rest.** Click `label:has([data-id=phan-lam-nghi])` (and `Bỏ và chuyển` if prep was started). The row is `idle` with no phase, and the ring reads `Làm · phiên 1/4`.
- **Tick done.** Run `playwright-cli -s=a check '[data-id=danh-sach-viec-nho] [role=group]:has-text("B1") input[type=checkbox]'` (every row has a checkbox, so name the row).
  Result: the row gets the class `da-xong` and `[data-id=nut-undo]` becomes enabled.
  `verify.ps1 db "select count(*) as done from daily_completion where deleted_at is null"` returns `1`.
- **Options.** Click `[data-id=danh-sach-viec-nho] [role=group]:has-text("B1") button:has-text("…")`, then `[data-id=vn-cong-tac-lap]`, fill `[data-id=vn-thuong]` with `Trà` and click `[data-id=vn-luu]`.
  Result: the row shows `🔁 hằng ngày` and `🎁`, the DB row has `repeats_daily: 1` and `reward: "Trà"`, and ticking it shows the toast `🎁 Thưởng: Trà` (`B1` is still ticked from the step before: undo or untick it first).
- **Delete.** Click `…` on a row, `[data-id=vn-xoa]`, then `[data-id=o-xac-nhan] >> role=button[name="Xóa"]`.
  Result: toast `Đã xóa việc nhỏ`, the row is gone and its `small_task` row has `deleted_at` set.
- **Undo.** Click `[data-id=nut-undo]`. The same query returns `0`.
- **Mode.** With `Làm + Nghỉ` selected, run `playwright-cli -s=a click '[data-id=chon-che-do] label:has-text("Ngắt quãng")'`.
  Result: the hint reads `Hết mỗi vòng thì dừng, chọn việc tiếp rồi bấm Chạy.`
  `verify.ps1 db "select (select json_extract(value,'$') from setting where id='timer_mode') as setting_mode, mode from timer_state"` returns `stepwise` twice.
  Click the `Liền mạch` label to switch back (hint `Tự chạy 4 phiên theo thứ tự danh sách, tự đổ chuông.`).
- **Duration out of range.** Run `playwright-cli -s=a fill '[data-id=tl-chuan-bi]' '61'`, then `press Enter`.
  Result: toast `Thời gian chuẩn bị phải từ 0 đến 60 phút`, and the input goes back to `10`. Ranges: prep 0–60, work 1–180, rest 1–60. An emptied box also goes back to its old value, with no toast and nothing saved.
- **Proof.** Snapshot `[data-id=trang-pomodoro]` into `target/verify-evidence/pomodoro/` and save the `small_task`, `daily_completion` and `timer_state` rows.

## Gotchas

- `check '[data-id=che-do-ngat-quang]'` times out: the radio input itself is hidden. Click its label instead.
- A click on a number in a timer box edits it and does not switch the timer. Click the label, or any other place in the box.
- Prep at `0` minutes cannot be picked: toast `Hãy đặt thời gian chuẩn bị ít nhất 1 phút`. Setting it to `0` while it is picked and unstarted puts the timer back to `idle`.
- Done is stored in `daily_completion` (one row per task per day), not in `small_task`.
- Phase lengths are in minutes (`tl-chuan-bi`, `tl-lam`, `tl-nghi`). Do not wait for a real phase to end. Prove the state change, not the full countdown.
- A phase end plays the app's own bell sound through Windows and shows a notification. It is audible on the test machine.
- `timer_state` is a single row (`id = 1`). Its `day` is the local date the timer last belonged to; the new-day reset compares it with today. Read it again after each action. Do not cache it.
- `Quay lại` (`nut-quay-lai`) leaves the timer `paused` and is disabled while the timer is `idle` or prep is picked but not started.
- Stepwise mode stops in `waiting` after each rest (ring label `chờ bấm Chạy`); `Chạy` resumes it. After the fourth rest, or when prep ends, the timer returns to `idle`. Reaching these needs a real phase end.
- The `↑` `↓` buttons of a small task show only in a window of 900 px or less. On a wide window drag the row.
- The new-day reset cannot be reached by clicking alone. It needs a real midnight or an older `timer_state.day` in the test database; the core test `a_new_day_starts_with_a_full_first_work_phase` covers the rule.
- The small-task rows and their checkboxes have no accessible names. Use the CSS selectors above.
- A small task's `…` button opens its options dialog `[data-id=o-viec-nho]` (rename, `vn-cong-tac-lap` repeat daily, reward, penalty, `vn-xoa` delete).
