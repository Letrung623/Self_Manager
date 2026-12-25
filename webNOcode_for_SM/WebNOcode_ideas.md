# Self Manager

## 0. Instructions for the implementing agents

- Build only what is in "First version" scope (section 14).
- Read "Future direction" (section 15) before choosing architecture and stack: do not build those features, but do not make choices that block them.
- This is an **installed, local-first app** (Windows installer `.exe` + Android `.apk`), not a hosted website. There is no server, no account, no cloud, no telemetry. "Backend" below means the local core inside the app.
- Core order: data model → state transitions → business rules → history log → local commands (section 10) → timetable import → LAN sync → backup → tests.
- Frontend: the mockup at `WebNOcode_FE/` (`index.html`, `base.css`, `hanh-vi.js`, `features/*.md`) is the source for screens, fields, navigation and looks. **The owner is strongly attached to this design: reuse its HTML structure and `base.css` as is; do not redesign.** Wire it per section 9. Do not add screens it lacks except items marked "no mockup yet", which must reuse existing classes (`o-bat-len`, `the`, `nut`, `nut-phu`, `o-dien`, `dong-cai-dat`...).
- Where `WebNOcode_FE/features/*.md` or mockup copy conflicts with this file, this file wins.
- All names, tasks, timetables, goals, diary text and devices in the mockup are sample data. The shipped app starts empty.
- Every acceptance criterion (AC-xx) becomes at least one automated test; name tests by their AC ID. Use an injectable clock and an injectable random source.
- Do not invent business rules not written here. Common technical defaults are allowed: write each one down as an assumption. If something is ambiguous, follow the default in "Unresolved items". Ask the user in chat only when a choice would be costly to reverse and is not covered here.
- The stack under "Locked stack" in section 16 was confirmed by the Owner and must not be replaced. Other items in section 16 are hints for /webnocode-tech and may be changed with a stated reason.
- UI language is Vietnamese; quoted Vietnamese strings are final copy. Code, identifiers, commits and docs are in English.

## 1. Summary

Self Manager is a free, offline, single-user personal productivity app for Windows and Android. It replaces a phone notes app that lacks the functions its owner, a university student, needs. It combines a four-quadrant list of verifiable outputs with deadlines and self-imposed penalties, a Pomodoro timer with a daily small-task list, a fixed weekly timetable, automatic placement of long-term work in free timetable slots, a year/quarter/week goal tree, and a PIN-locked encrypted diary. A person's own devices are paired by QR code and sync everything directly over the same local network. Data exists only on those devices.

## 2. Glossary

| Domain term | Meaning | Code name |
|---|---|---|
| Việc (Actually Output) | A task with a verifiable output, placed in a quadrant | `task` |
| Cột nhập nhanh | Tasks typed but not yet placed | quadrant `inbox` |
| Deadline / Quan trọng / Không quan trọng lắm / Nhờ người khác | The four quadrants | `deadline` / `important` / `minor` / `delegated` |
| Hạn chót | Due date and time | `due_at` |
| Quá hạn | Past due and not done, in the Deadline quadrant | `overdue` (derived) |
| Thưởng / Phạt | Free-text self reward / penalty | `reward` / `penalty` |
| Thưởng – Phạt mặc định | Default reward/penalties in Settings | `default_*` settings |
| Đã chịu phạt | Owner confirms having served a penalty | penalty state `served` |
| Việc nhỏ | Item in the daily Pomodoro list | `small_task` |
| Lặp lại hằng ngày | Small task that returns every day | `repeats_daily` |
| Phiên | One completed 25-minute (configurable) work phase | `focus_session` |
| Liền mạch / Ngắt quãng | Continuous / step-by-step timer mode | `continuous` / `stepwise` |
| Thời khóa biểu (TKB) | A weekly timetable, repeated every week | `timetable` |
| Sự kiện | A block in a timetable | `event` |
| Đầu việc | Event category with a name and colour | `category` |
| Buổi (Sáng, Chiều, Tối, Khuya) | Part of the day in which events live | `day_part`: `morning`, `afternoon`, `evening`, `night` |
| Tiết | School period number (1-10), only seen in imported files | `period` (import only) |
| Việc dài hạn / Lộ trình | Long-term work auto-placed each week | `roadmap_item` |
| Buổi tự xếp 🧭 | Event created by the app for a roadmap item | `event.source = roadmap` |
| Mục tiêu năm / 3 tháng / tuần | Goal levels | `goal.level`: `year`, `quarter`, `week` |
| Nhật ký / trang | Diary / one diary entry per date | `diary_entry` |
| Mã khôi phục | One-time-shown code that opens the diary if the PIN is lost | `recovery_code` |
| Máy đã ghép | A paired device | `paired_device` |

## 3. Actors and permissions

There is one human actor, the **Owner** (whoever installed the app). No staff, no roles, no remote users.

| Action | Owner on this device | Paired device (automatic sync) | Unpaired device on the network |
|---|---|---|---|
| Read/change tasks, Pomodoro, timetable, roadmap, goals, settings | allow | allow (through sync) | deny |
| Read/change diary text | allow after PIN or recovery code | receives ciphertext and wrapped keys only | deny |
| Change PIN | allow with current PIN, or after recovery code | receives new wrapped key | deny |
| Create recovery code | allow only with diary unlocked by PIN | receives new wrapped key | deny |
| Pair a device | allow (QR, physical access to both devices) | deny | deny |
| Unpair a device | allow | deny | deny |
| Export / restore backup | allow | deny | deny |

## 4. Data model

Every synced entity has `id` (UUID), `created_at`, `updated_at`, `updated_by_device`, per-field version stamps (BR-20) and `deleted_at` (nullable tombstone). "Delete" in the UI sets `deleted_at`; rows are never physically removed, except by "erase diary" (UC-16 E4), which wipes diary ciphertext but leaves tombstones.

**task**: `title` (string 1-200, required); `quadrant` (`inbox|deadline|important|minor|delegated`, default `inbox`); `due_at` (timestamp, nullable; required when quadrant is `important` or `minor`); `link` (string ≤2000, nullable, any text: address or URL); `note` (≤10000, nullable); `reward` (≤300, nullable); `penalty` (≤300, nullable); `delegate_name` (≤100, nullable, only used in `delegated`); `auto_pushed_from` (`important|minor`, nullable); `position` (orderable); `completed_at` (nullable); `completed_from` (quadrant, nullable); `source_goal_id` (→ goal, nullable).

**penalty_event**: `kind` (`task_default|task_own|pomodoro_default|small_task_own`); `source_id` (task or small_task, nullable for `pomodoro_default`); `source_title` (snapshot); `text` (snapshot of penalty text); `triggered_for` (due timestamp, or local date for Pomodoro kinds); `state` (`pending|served|voided`); `served_at`. `id` is deterministic, so two devices never create duplicates: `task_default:<task>`, `task_own:<task>`, `small_task_own:<small_task>`, `pomodoro_default:<YYYY-MM-DD>`. Never deleted from the UI.

**small_task**: `title` (1-200); `position`; `repeats_daily` (bool, default false); `done_at` (nullable); `archived_on` (local date, nullable); `reward`, `penalty` (≤300, nullable).

**daily_completion**: one per `small_task` per local date on which it was ticked: `small_task_id`, `date`, `done_at`. Kept as history.

**focus_session**: `ended_at`, `date` (local date of `ended_at`), `minutes` (configured work minutes), `small_task_id` (nullable), `small_task_title` (snapshot).

**timer_state** (device-local, NOT synced): `phase` (`idle|prep|work|rest`), `running` (bool), `phase_ends_at`, `remaining_ms` when paused, `cycle_index` (1-4), `mode` (`continuous|stepwise`).

**timetable**: `name` (1-100, default "Lịch tạo ngày dd/mm/yyyy"); `created_at`; exactly one is active via setting `active_timetable_id`. 1-n `event`.

**category**: `name` (1-100, unique case-insensitive after trimming); `color` (1-9, mapping to CSS classes `dm-1`..`dm-9`). Shared by all timetables.

**event**: `timetable_id`; `category_id`; `weekday` (1=Thứ 2 ... 7=Chủ Nhật); `start` and `end` (HH:MM, 24h); `note` (≤200); `source` (`manual|import|roadmap`); `roadmap_item_id` (required iff source `roadmap`); `needs_review` (bool, default false).

**roadmap_item**: `title` (1-200); `priority` (1|2|3 = sessions per week); `session_minutes` (30-240, step 15, default 120); `category_id`.

**goal**: `level`; `parent_id` (null for `year`; a `year` goal for `quarter`; a `quarter` goal for `week`); `title` (1-300); `achieved_at` (nullable); `position`.

**diary_entry**: `date` (unique local date); `ciphertext`, `nonce`; plaintext is never stored, logged or indexed.

**diary_keys**: `pin_wrap`, `recovery_wrap` (nullable), salts and KDF parameters (BR-17).

**settings** (synced, single record): `owner_name` (≤60); `default_reward_pomodoro`, `default_penalty_overdue`, `default_penalty_pomodoro` (≤300, nullable, initially empty); `night_enabled` (default false); `prep_minutes` (0-60, default 10); `work_minutes` (1-180, default 25); `rest_minutes` (1-60, default 5); `timer_mode` (default `continuous`); `active_timetable_id`.

**paired_device**: `device_id`, `name`, `type` (`phone|computer`), `public_key`, `last_synced_at`, `revoked_at`. Local to each device's trust list.

Deletion behaviour: task, small_task, event, roadmap_item (also deletes its events in all timetables), goal (cascades to children), timetable (cascades to events; the active one cannot be deleted): soft delete after a confirmation dialog. category: refused while any non-deleted event or roadmap item uses it. penalty_event, focus_session, daily_completion: no delete action.

## 5. States

**task** (any transition not listed is forbidden)

| From | To | Trigger | Precondition |
|---|---|---|---|
| `inbox` or any quadrant | `important`, `minor` | Owner drags or uses move button | `due_at` supplied and in the future; BR-02 then applies at once |
| `inbox` or any quadrant | `deadline`, `delegated` | Owner | none; any existing `due_at` is kept |
| `important`, `minor` | `deadline` | System | BR-01 |
| any quadrant except `inbox` | done | Owner ticks | none |
| done | `completed_from` | Owner "↩ Hoàn lại" or unticks | none; BR-01 and BR-03 re-evaluated |
| done | chosen quadrant | Owner drags it up | same as moving to that quadrant |
| any | deleted | Owner | confirmation |

**penalty_event**: (created) → `pending`; `pending` → `served` (Owner "Đã chịu phạt"); `pending` → `voided` (System, only BR-05). `served` and `voided` are final.

**small_task**: open ↔ done (Owner tick, untick or Undo only; the timer never ticks). At 00:00: done and non-repeating → archived; done and repeating → open; open → stays open.

**timer**: `idle` → `prep` (Chạy, or straight to `work` when `prep_minutes`=0) → `work` → `rest` → `work`... per BR-08. Any phase: running ↔ paused; "Quay lại" resets the current phase to its full length and pauses it. After the last `rest` → `idle`.

**diary**: no PIN yet → locked (PIN created) → unlocked (correct PIN or recovery code) → locked ("Khóa lại", leaving the diary pages, app closed, or app in background for 60 s).

**goal**: open ↔ achieved (Owner only, at every level; never automatic).

## 6. Use cases

Operating context for all: one person, on a Windows laptop (mouse, keyboard, webcam optional) or an Android phone (touch, camera), often offline.

### UC-01 Capture and place a task
- Screens: S-01. Input: type, drag, tap.
- Main flow: 1. Owner types a title, presses Enter or ＋. 2. It appears in the quick column. 3. Owner drags it to a quadrant, or taps a move button on the phone. 4. For Quan trọng / Không quan trọng lắm, dialog `o-chon-han` asks for date and time. 5. "Đưa vào ô" places it.
- Result: task stored in the quadrant; counts updated.
- Exceptions: E1 empty title → not added, focus stays. E2 dialog cancelled → task stays where it was. E3 due time not in the future → inline error "Hạn chót phải ở tương lai", nothing changes. E4 due within 72 h → placed in Deadline with toast "Còn dưới 3 ngày nên việc vào thẳng ô Deadline".
- Rules: BR-01, BR-02.

### UC-02 View, edit, delete a task
- Screens: S-01 dialog `o-chi-tiet-viec`.
- Main flow: 1. Tap the title. 2. Edit title, due, link, note, reward, penalty; for a delegated task also "Nhờ ai". 3. Lưu.
- Result: fields stored; BR-01/BR-03 re-evaluated. Icons 🎁/⚡ show iff own reward/penalty is set. If `link` starts with `http://` or `https://`, an open action launches the system browser.
- Exceptions: E1 clearing due on Quan trọng / Không quan trọng lắm → refused "Ô này bắt buộc có hạn chót". E2 Xóa → confirm, then soft delete; existing pending penalties remain.

### UC-03 Complete and restore a task
- Main flow: 1. Tick. 2. Task moves to "Những việc đã xong" (collapsed by default, newest first, kept indefinitely). 3. If it has an own reward, toast "🎁 Thưởng: <text>".
- Restore: "↩ Hoàn lại" or untick → original quadrant; dragging up → chosen quadrant.
- Exceptions: E1 restored after its due time → goes to Deadline as Quá hạn per BR-01/BR-03.

### UC-04 Auto-push and overdue penalties
- Actor: System, evaluated at app start, on resume, every minute while running, at 00:00, and after each sync or backup restore.
- Main flow: 1. BR-01 pushes tasks. 2. BR-03 creates penalties. 3. Popup `o-phat-kich-hoat` opens for each newly created task penalty (one popup listing all its texts). 4. Red banner stays at the top of Actually Output while any penalty is pending. 5. Owner presses "Đã chịu phạt".
- Result: penalty `served`; banner disappears when none is pending. With several pending, the banner shows the oldest plus "+n hình phạt khác"; its buttons act on the one shown.
- Exceptions: E1 "Để sau" or ✕ closes only the popup. E2 no default and no own penalty text → red "Quá hạn" label only. E3 app closed at due time → evaluated at next start.
- Rules: BR-01, BR-03, BR-04, BR-05.

### UC-05 Maintain today's small tasks
- Screens: S-02, dialog `o-viec-nho`.
- Main flow: 1. Type by hand, Enter or Thêm. 2. Reorder by drag (phone: ↑ ↓). 3. "…" opens name, daily repeat, reward, penalty, Xóa. 4. Owner ticks when done.
- Result: list, "x/y việc" chip and "đang làm" mark updated. Ticking an item with own reward shows the reward toast.
- Exceptions: E1 "↶ Undo" reverts the most recent tick/untick made today on this device, repeatedly until none is left; then the button is disabled.
- Rules: BR-06, BR-07, BR-09.

### UC-06 Run the Pomodoro timer
- Main flow: 1. Choose mode and, if wanted, durations. 2. Chạy. 3. Phases run per BR-08 with a bell at the end of every phase. 4. A finished work phase is recorded as a focus session; header chip and "Hôm nay: x/4 phiên · y phút tập trung" update.
- Result: focus sessions stored. No small task is ever ticked by the timer.
- Exceptions: E1 phone screen off or app in background → bell still rings via an OS-scheduled alarm. E2 app restarted mid-phase → remaining time restored from `phase_ends_at`; phases elapsed while the process was dead are advanced as if it had run. E3 duration edited while a phase runs → applies from the next phase of that type; if idle or paused at full length, applies immediately. E4 invalid duration → reverts to the previous value. E5 notification/alarm permission refused → in-app bell only, with a one-time explanation and a button to system settings.

### UC-07 Close the day
- Actor: System at 00:00 local time, or at next start for each missed midnight in order.
- Main flow: BR-07 → BR-06 rollover → session counter starts at 0 → diary opens a new page date.

### UC-08 Import a timetable
- Screens: S-03 → S-04.
- Main flow: 1. Owner chooses or drops a file (`.xlsx .csv .ics .pdf`) or an image (`.png .jpg .jpeg`). 2. App parses locally (BR-14). 3. A new timetable is created and S-04 opens with the rows, doubtful ones highlighted. 4. Owner fixes rows. 5. "Xong → Xem lịch" activates it and places roadmap items (BR-12).
- Exceptions: E1 nothing recognised → "Không đọc được lịch trong file này", offer "Tự nhập tay", no timetable created. E2 conflicts or incomplete rows remain → "Xong" is blocked and those rows are marked with the reason. E3 unsupported type or >20 MB → refused with message.

### UC-09 Edit a timetable and categories
- Screens: S-04, dialogs `o-su-kien`, `o-danh-muc`.
- Main flow: add, edit, delete events; add, rename, recolour categories. Each change is saved at once.
- Exceptions: E1 invalid or overlapping time → BR-10 message, not saved. E2 new manual event overlaps a 🧭 event → BR-13. E3 deleting a category in use → "Đầu việc này đang được dùng trong lịch, không xóa được". E4 duplicate category name → refused.

### UC-10 Manage several timetables
- Trigger: "⟲ Nhập lại lịch" on S-04 opens the window "Các lịch đã tạo" (no mockup yet).
- Main flow: list newest first with name, creation date/time, number of events and "Đang dùng" on the active one. "+ Tạo lịch mới" → S-03. "Mở lại" on an old one → becomes active and S-04 opens. Rename and Xóa are available.
- Result: old timetables are always kept unchanged. Closing the window changes nothing, and it can be reopened any time.
- Exceptions: E1 leaving S-03 without importing keeps the previously active timetable. E2 Xóa on the active one is disabled. E3 reopened timetable lacks newer roadmap items → BR-12 places only what is missing.

### UC-11 View the week
- Screens: S-05, read-only. Opens directly when an active timetable exists, otherwise S-03 opens.
- Result: grid per BR-11 with the current week's dates and today highlighted.

### UC-12 Manage long-term work
- Screens: S-06, dialog `o-them-lo-trinh`.
- Main flow: 1. Enter title, priority, minutes. 2. "🧭 Xếp lịch". 3. BR-12 places sessions. 4. Report the result.
- Editing via ✎: title change only renames; priority or minutes change removes this item's 🧭 events in the active timetable and places again. Edit mode adds a Xóa button.
- Exceptions: E1 partial → "Đã thêm: Thứ 3 13:00–15:00, Thứ 6 18:30–20:30. Còn thiếu 1 buổi vì lịch đã full". E2 none → "Lịch của bạn đã full", warning box shown; item is kept with 0 sessions and a "Xếp lại" action. E3 no active timetable → an empty manual timetable is created and activated first.

### UC-13 Manage goals
- Screens: S-07, dialog `o-them-muc-tieu`.
- Main flow: add a year goal; add children with ＋ (level and parent preselected); expand/collapse; tick "đã đạt". Tapping a title opens the dialog in edit mode with Xóa.
- Shortcuts on week goals: "→ Actually Output" creates a quick-column task with the same title; "→ Lộ trình" opens the roadmap dialog with the title prefilled.
- Exceptions: E1 Xóa on a goal with children → confirmation states how many children go with it. E2 pressing "→ Actually Output" again while a non-deleted, unfinished task from that goal exists → toast "Việc này đã có ở Actually Output", no duplicate.
- Rules: BR-15.

### UC-14 Write today's diary
- Screens: S-08 → S-09.
- Precondition: PIN exists. First ever visit shows PIN creation (no mockup yet): enter a 6-digit PIN twice → recovery code shown once → Owner confirms "Tôi đã chép lại" → diary opens.
- Main flow: 1. Enter PIN, "Mở khóa". 2. Today's page opens editable. 3. Autosave 1 s after typing stops and on lock or leave; "đã lưu HH:MM" updates.
- Exceptions: E1 wrong PIN → "Sai mã PIN", dots cleared, BR-18 delay. E2 00:00 passes while writing → text stays on the date on which the page was opened; a hint offers to open the new day. An empty page is not stored.

### UC-15 Review and edit old diary pages
- Screens: S-09, S-10, S-11.
- Main flow: "Xem lại" lists past written dates, newest first, with the first line → opens read-only → "Chỉnh sửa" → Lưu or Hủy → "← Về hôm nay".
- Exceptions: E1 leaving with unsaved edits → confirm discard.

### UC-16 Diary security
- Screens: S-12, dialogs `o-doi-pin`, `o-ma-khoi-phuc`, `o-dung-ma-khoi-phuc`.
- Main flow: change PIN (current + new twice). Create recovery code: asks for the PIN first, shows the code once; the old code stops working. Forgot PIN: enter recovery code → set new PIN → diary opens.
- Exceptions: E1 current PIN wrong. E2 new PINs differ or are not 6 digits. E3 wrong recovery code. E4 both lost: in the recovery dialog, "Xóa nhật ký và đặt PIN mới" (no mockup yet) requires typing `XOA NHAT KY`; erases all diary pages and creates a new key. No backdoor exists.

### UC-17 Pair and unpair devices
- Screens: S-12, dialog `o-quet-qr`.
- Main flow: 1. Both devices are on the same local network with the app open. 2. One shows its QR in Settings, the other scans with "Quét mã QR". 3. Both show the other device as paired. 4. First sync merges both data sets.
- Exceptions: E1 not reachable → "Hai máy phải chung Wi-Fi và cùng mở app". E2 expired or foreign QR → refused. E3 camera permission refused or no camera → explain and suggest scanning from the other device. E4 "Gỡ" → confirm; the pair stops syncing; each device keeps its own copy. E5 both devices already have diaries → BR-19.

### UC-18 Sync
- Actor: System. Precondition: paired devices, same local network, app open on both (Android: foreground, or running a timer). 
- Main flow: discover → authenticate → exchange changes both ways → push later changes live. Status chip and sidebar footer update.
- Exceptions: E1 connection lost mid-way → applied batches stay, rest resumes next time; no partial record is ever applied. E2 peer app uses an incompatible version → "Hãy cập nhật app trên máy kia", nothing is applied.
- Rules: BR-20, BR-21.

### UC-19 Backup and restore
- Screens: S-12, section "Sao lưu" (no mockup yet).
- Main flow: "Lưu bản dự phòng ra file" → choose a password (min 8 characters, twice) → system save dialog, file `SelfManager-YYYY-MM-DD.smbackup`. "Khôi phục từ file" → pick file → password → summary of contents → confirm → merge.
- Exceptions: E1 wrong password or damaged file → nothing changes. E2 backup newer than the app → asks to update the app.
- Rules: BR-22.

### UC-20 Settings and first launch
- Screens: S-12. Default reward/penalties, night switch, owner name; saved on change.
- First launch (no mockup yet): one dialog asks for a display name (skippable → the sidebar shows only "Self Manager").
- Turning night off with existing night events → events stay and the Khuya row stays visible while it holds events; no new 🧭 event is placed there.

## 7. Business rules

### BR-01 Three-day auto-push
- A not-done task in `important` or `minor` with `due_at - now ≤ 72 h` moves to `deadline`; `auto_pushed_from` is set and chip "↪ tự đẩy từ <ô cũ>" shows.
- `inbox` and `delegated` tasks are never pushed.
- Applies to: UC-01..04. Example: due 22/12 21:00 → pushed at 19/12 21:00; at 19/12 20:59 it still stays.

### BR-02 Mandatory due date
- Entering `important` or `minor` requires a future `due_at`. In `deadline` and `delegated` it is optional. If BR-01 already holds on entry, the task lands in `deadline` directly.
- Applies to: UC-01, UC-02, UC-03.

### BR-03 Overdue
- A not-done task in `deadline` with `now > due_at` shows "Quá hạn" and triggers BR-04. A task without `due_at`, or in `delegated`/`inbox`, is never overdue.
- Example: due 15/12 23:59:00; at 23:59:00 not overdue, at 23:59:01 overdue.

### BR-04 Task penalties: default AND own, once per task
- On first becoming overdue, create one `penalty_event` for the non-empty default overdue penalty and one for the task's non-empty own penalty. Both apply together.
- Each fires at most once in the life of a task, even if the due date is changed or the task is restored later. Text is a snapshot: later edits do not change it.
- Completing or deleting the task does not clear a pending penalty.
- Example: default "Không xem YouTube 2 ngày", own "Rửa chén 3 ngày" → 2 penalties; new due date missed again → still 2.

### BR-05 Voiding after sync
- After a sync, a `pending` task penalty becomes `voided` if the merged task has `completed_at ≤ due_at`. A `pending` Pomodoro penalty becomes `voided` if merged data shows its condition (BR-07) was not met on that date. `served` ones are left alone.
- Example: phone ticks a task at 22:00 (due 23:59) offline; laptop creates a penalty at 23:59:01; after sync it is voided.

### BR-06 Small-task rollover at 00:00
- Not done → stays on the list in its position. Done and not repeating → archived off the list. Done and repeating → unticked again, same row. An unfinished repeating task stays one row and is never duplicated.

### BR-07 Daily Pomodoro penalty
- The day ends at 00:00 local time. If at that moment at least one small task is not ticked, create one `pomodoro_default` penalty for the ending day (if the default text is non-empty). Repeating tasks count like any other.
- An empty list, or all ticked → no penalty. There is no "day off" button.
- A small task with its own penalty that is not ticked at 00:00 also creates `small_task_own`, once per small task (for a repeating one: once in its life until its penalty text is edited, which appends a new revision to the deterministic id).
- If the app was closed over several midnights, each missed day is evaluated; one default penalty per day.
- Example: 6 tasks, 5 ticked at 00:00 on 17/12 → one penalty for 16/12.

### BR-08 Timer sequence
- Chạy from idle: `prep` (skipped if 0) then up to 4 cycles of `work` + `rest`.
- `continuous`: all 4 cycles run automatically, then idle. `stepwise`: after each `work` + `rest` the timer stops and waits for Chạy; `prep` is not repeated until the 4 cycles are finished.
- Every phase end rings. Only a fully elapsed `work` phase counts as a session.
- Example with defaults: 10 + 4×(25+5) = 130 minutes, 4 sessions, 100 focus minutes.

### BR-09 Current small task and daily counters
- "Đang làm" is always the first unticked small task from the top. If it is not ticked when a work phase ends, the next phase stays on it. The app never ticks anything.
- "Hôm nay: x/4 phiên" counts sessions with today's date; the target is fixed at 4 and x may exceed it (5/4; dots stay at 4 filled). Focus minutes = sum of `minutes`.
- The reward banner shows the default Pomodoro reward and "a/b việc" (ticked/total today), hidden when the reward text is empty. When b>0 and a=b it reads "🎁 Đã xong hết hôm nay, nhận thưởng: <text>".

### BR-10 Valid events
- Day parts: Sáng 07:00–11:35, Chiều 13:00–17:30, Tối 18:30–21:00, Khuya 21:11–06:00 next day (only when enabled).
- An event must lie entirely inside one enabled day part, with `end` after `start` and at least 15 minutes. Outside → "Giờ phải nằm trọn trong một buổi". In Khuya, times 00:00–06:00 belong to the weekday on which the night began.
- Two events of one timetable on the same weekday must not overlap; touching (end = start) is fine. Overlap with a fixed event → "Trùng giờ với <đầu việc> <giờ>".
- Example: 07:00–09:30 and 09:30–11:00 valid; 07:00–09:30 and 09:29–11:00 invalid; 11:00–12:00 invalid.

### BR-11 Grid drawing
- Columns: Buổi, Giờ, Thứ 2..Chủ Nhật. Blocks are positioned and sized by real time inside the day part and coloured by category. A day part with no event all week collapses to one thin row with only its name and 7 blank cells. Khuya appears when enabled or when it holds events. 🧭 blocks have a dashed border.

### BR-12 Placing roadmap sessions
- Required sessions per week = priority (1, 2, 3). Missing = required − this item's 🧭 events in the active timetable.
- For each missing session: candidates are all start times on a 15-minute grid from each enabled day part's start, where the full session fits free of any event. Choose randomly, but only among weekdays with no session of this item yet; if none qualifies, among all candidates. Never shorten or split a session.
- Place as many as possible and report placed and missing counts. Several items: higher priority first, then older first.
- Runs on: "Xếp lịch", "Xếp lại", activation of a new or reopened timetable. Existing 🧭 events are not moved when nothing is missing.
- The 🧭 event's category is the one with the same name as the item, else a new category with the least-used colour.
- Example: priority 3, 120 minutes, only two 2-hour gaps free → 2 placed, 1 missing.

### BR-13 Roadmap yields to fixed events
- Saving a manual event that overlaps 🧭 events succeeds; the overlapped 🧭 events are removed and placed again by BR-12; a toast names the new times, or reports what is missing. The Owner may edit or delete a 🧭 event by hand in S-04; a hand-edited one must not overlap anything. A hand-deleted session counts as missing at the next placement run only.

### BR-14 Import parsing and period-to-time estimates
- All parsing and OCR run on the device. Nothing is uploaded.
- The app stores clock times only, never periods. When the source gives period numbers, use these estimates and set `needs_review=true` so the row is highlighted until the Owner saves it or presses "Xong": 1 07:00–07:50, 2 07:55–08:45, 3 08:50–09:40, 4 09:50–10:40, 5 10:45–11:35, 6 13:00–13:50, 7 13:55–14:45, 8 14:50–15:40, 9 15:45–16:35, 10 16:40–17:30. Consecutive periods of one class merge into one event: first start to last end.
- Category = subject name without code; `note` = room. The same subject reuses one category. Subjects without weekday or period are skipped.
- Example: "Mạng máy tính, Thứ 4, tiết 1;2;, G8.104" → Thứ 4 07:00–08:45.

### BR-15 Goal progress
- A quarter goal shows achieved week children / all week children, rounded to a whole percent; with no children the bar is hidden. Ticking is manual at every level; finishing a linked task or all children never ticks a goal.
- Example: 1 of 3 → 33%.

### BR-16 Free-time figures (S-06 side panel)
- Total = enabled day parts × 7 (default 11h35 × 7 = 81h05). Lịch cố định = sum of non-roadmap events; Lộ trình đã xếp = sum of 🧭 events; Còn trống = total − both.
- If night is disabled, night events are excluded from all figures.
- Example: 19h50 fixed + 12h roadmap → 49h15 free.

### BR-17 Diary encryption
- Each entry is encrypted with a random 256-bit diary key using authenticated encryption. The diary key is stored only wrapped:
  - `pin_wrap`: key derived by a memory-hard KDF from PIN + a random 256-bit `pair_secret`. `pair_secret` is kept in the OS key store (Windows DPAPI, Android Keystore-protected), shared with paired devices at pairing, and never written to the database or a backup. Copying the app's files alone therefore does not allow guessing the PIN.
  - `recovery_wrap`: key derived from the recovery code (16 random characters, unambiguous alphabet, shown as XXXX-XXXX-XXXX-XXXX).
- The same PIN works on all paired devices. Losing both PIN and recovery code makes the diary unrecoverable; the Owner accepted this.
- Decrypted text and key live in memory only while unlocked. On Android, diary screens block screenshots and the recents preview.

### BR-18 PIN attempts
- After 5 consecutive failures, wait 30 s; each further failure doubles the wait, up to 1 h. The counter survives restart and resets on success. Recovery code entry has its own identical counter. Data is never erased because of failures.

### BR-19 Pairing with existing diaries
- If only one device has a diary, the other adopts its keys. If both have one, the device showing the QR keeps its keys and PIN; the scanning device asks for its own PIN, re-encrypts its pages with the shared key, then merges. Cancelling aborts the pairing with no change on either device.

### BR-20 Merge
- Both directions, all entities of section 4 except `timer_state`, `paired_device` and secrets. Independent changes to different records or different fields are all kept. Same field changed on both: the later change wins, ordered by a hybrid logical clock with device id as tie-break. A delete and an edit: the later wins.
- Diary exception: if the same date was edited on both since their last sync, keep both texts, earlier first, separated by the line "--- Bản từ <tên máy> ---". This happens when the diary is next unlocked, since it needs the key.
- A merge may break an invariant (overlapping events, two categories with one name): keep all data; flag overlapping events `needs_review`; merge same-named categories into the older one; if two diaries of a date exist, apply the diary exception. All devices must converge to identical data.

### BR-21 Sync reach and trust
- Same local network only. No relay, no rendezvous or STUN/TURN service, no third-party network, no internet traffic. All traffic is end-to-end encrypted and mutually authenticated with keys exchanged through the QR. A QR carries a one-time token valid for 5 minutes and is refreshed automatically.
- Any number of devices can be paired. Devices paired with a common device receive each other's data through it.

### BR-22 Backup
- A backup holds all synced entities, diary ciphertext and `recovery_wrap`, encrypted with the chosen password. It excludes `pair_secret`, `pin_wrap`, paired devices and timer state.
- Restore merges by BR-20 and never deletes newer local data. On a device without the matching `pair_secret` and PIN, diary pages open with the recovery code, then a new PIN is set. If the device already has a different diary key, the recovery code is asked for and pages are re-encrypted with the local key.
- If no recovery code exists, export warns that diary pages cannot be opened on another device.

## 8. Audit trail

Single user, no money, stock or debt: no approval flow and no visible audit screen. Keep only history that rules, sync and future statistics need:
- `penalty_event`, `focus_session`, `daily_completion` and archived small tasks are permanent and have no delete action. Penalties are voided, never removed.
- Field version stamps (device, time) exist on all synced entities.
- Technical logs must never contain titles, notes, diary text, PIN, codes or keys.

## 9. Screens

Paths are in `WebNOcode_FE/index.html`; `#x` means `[data-id="x"]`. All screens serve both devices.

| ID | HTML | Purpose | UC | Status |
|---|---|---|---|---|
| S-00 | `#thanh-ben`, `#dau-trang` | Shell: menu, date, sync status, session chip | 06, 18 | mockup |
| S-01 | `#trang-actually-output`, dialogs `#o-chon-han`, `#o-chi-tiet-viec`, `#o-phat-kich-hoat` | Task matrix; start page | 01-04 | mockup |
| S-02 | `#trang-pomodoro`, dialog `#o-viec-nho` | Timer and small tasks | 05-07 | mockup |
| S-03 | `#trang-tkb-nhap` | Import step 1 | 08 | mockup |
| S-04 | `#trang-tkb-sua`, dialogs `#o-su-kien`, `#o-danh-muc` | Review step 2 | 08, 09 | mockup |
| S-05 | `#trang-tkb-xem` | Week view step 3 | 11 | mockup |
| S-06 | `#trang-lo-trinh`, dialog `#o-them-lo-trinh` | Long-term work | 12 | mockup |
| S-07 | `#trang-muc-tieu`, dialog `#o-them-muc-tieu` | Goals | 13 | mockup |
| S-08 | `#trang-nhat-ky-khoa`, dialog `#o-dung-ma-khoi-phuc` | Diary lock | 14, 16 | mockup |
| S-09 | `#trang-nhat-ky` | Today's page | 14 | mockup |
| S-10 | `#trang-nhat-ky-cu` | Old page, read-only | 15 | mockup |
| S-11 | `#trang-nhat-ky-cu-sua` | Old page, editing | 15 | mockup |
| S-12 | `#trang-cai-dat`, dialogs `#o-doi-pin`, `#o-ma-khoi-phuc`, `#o-quet-qr` | Settings | 16, 17, 19, 20 | mockup |
| S-13 | dialog "Các lịch đã tạo" | Timetable list | 10 | no mockup yet |
| S-14 | PIN creation in the `.hop-khoa` layout | First diary use | 14 | no mockup yet |
| S-15 | "Sao lưu" card in S-12 + password dialogs | Backup | 19 | no mockup yet |
| S-16 | Name dialog + name field in S-12 | First launch | 20 | no mockup yet |

Shared: every `o-bat-len` closes on ✕, Escape and Android Back without saving. Toasts use `.thong-bao-nho`. The delete buttons get a confirmation dialog. Demo toasts (`data-action="thong-bao"`) are replaced by real results. Commands refer to section 10.

**S-00**: `#ngay-hom-nay` = weekday, date, ISO week. `#trang-thai-dong-bo` and `#chan-menu-dong-bo` = "Đã đồng bộ" / "Đang đồng bộ" / "Mất kết nối" / "Chưa ghép máy" + latest peer and time. `#chip-dem-pomo` = BR-09. `#logo small` = `owner_name`. Menu buttons: navigation; "Thời khóa biểu" per UC-11; "Nhật ký" always goes to S-08 when locked. `#nut-mo-menu` toggles the sidebar; `#thanh-ben` is initially visible on desktop widths as in `base.css`.

**S-01**:
- `#dai-dang-chiu-phat`: oldest pending penalty text and reason; `#nut-xem-phat` opens `#o-phat-kich-hoat`; `#nut-da-chiu-phat` and `#pk-da-chiu` → C-06; `#pk-de-sau` closes. Pomodoro penalties show here too, reason "chưa xong danh sách Pomodoro ngày dd/mm".
- Quadrants `#o-deadline`, `#o-quan-trong`, `#o-khong-qt`, `#o-nho`: count `.dem`, cards sorted by `position`; overdue cards get `.qua-han`. Card: title → detail dialog; tick → C-04; drag or `.chuyen-o` buttons → C-03; "còn n ngày" chip in Deadline when not overdue (whole days left; "còn n giờ" under 24 h); `👤` = `delegate_name`.
- `#o-nhap-nhanh` + `#nut-them-nhanh` → C-01. `.manh-nhap` = `inbox` tasks; clicking one's title opens the detail dialog.
- `#khu-da-xong`: count, title, "từ <ô>", tick/`Hoàn lại`/drag → C-05.
- `#o-chon-han`: `#o-han-ngay`, `#o-han-gio` → `due_at`; prefilled with the existing due, otherwise empty.
- `#o-chi-tiet-viec`: `#ct-ten`, `#ct-han-ngay`, `#ct-han-gio`, `#ct-link`, `#ct-ghi-chu`, `#ct-thuong`, `#ct-phat` → C-02; `#ct-xoa` → C-07. Add one field "Nhờ ai" (`delegate_name`) shown only for `delegated`: the mockup displays the name but offers no input.

**S-02**: `#dai-phan-thuong` BR-09. `#dong-ho-tron` ring and countdown, chip "Chuẩn bị" / "Làm · phiên i/4" / "Nghỉ". `#viec-dang-lam` BR-09 ("Chưa có việc nào" if none). `#tl-chuan-bi`, `#tl-lam`, `#tl-nghi`, `#chon-che-do` → C-40; the hint text changes with the mode, for Ngắt quãng: "Hết mỗi vòng thì dừng, chọn việc tiếp rồi bấm Chạy." `#nut-chay`, `#nut-tam-dung`, `#nut-quay-lai` → C-13. `#bo-dem-phien` BR-09. `#o-them-viec-nho`, `#nut-them-viec-nho` → C-08; rows: tick → C-10, ↑ ↓ and drag → C-11, "…" → `#o-viec-nho` (`#vn-tuy-chon-ten`, `#vn-cong-tac-lap`, `#vn-thuong`, `#vn-phat`, `#vn-luu` → C-09, `#vn-xoa` → C-12). `#nut-undo` → C-10 undo.

**S-03**: `#nut-chon-file` and its drop zone, `#nut-chon-anh` and its drop zone → C-14; add `.pdf` to the file hint. `#nut-tu-nhap-tay` → C-15, then S-04.

**S-04**: `#bang-su-kien` = events sorted by weekday and start, count chip, `needs_review` rows highlighted with "kiểm tra lại giờ". `#nut-them-su-kien`, ✎ → `#o-su-kien` (`#sk-o-dau-viec`, `#sk-o-thu`, `#sk-o-bat-dau`, `#sk-o-ket-thuc`, `#sk-o-ghi-chu`) → C-17; 🗑 → C-18. `#danh-muc-dau-viec` and `#o-danh-muc` → C-19, C-20. `#nut-nhap-lai-lich` → S-13. `#nut-xong-xem-lich` → C-16, then S-05. 🧭 events show note "tự xếp từ Lộ trình".

**S-05**: grid from C-21, legend lists the visible day parts ("(trống)" when empty). `#nut-chinh-sua-tkb` navigation only.

**S-06**: cards = title, priority bars and label, sessions/week, minutes, placed times; missing sessions show "Thiếu n buổi" and "Xếp lại" → C-24. `.bieu-lon` shows the first two letters of the title on the category colour (the mockup's per-item emoji has no input and is not stored). `#quy-gio-trong` BR-16. `#vi-du-full` is visible only when some item has missing sessions. `#nut-mo-rong-gio` navigation. Dialog → C-22; Xóa in edit mode → C-23.

**S-07**: tree from C-25; ticks → C-27; ＋ and `#nut-them-muc-tieu-nam` → dialog → C-26; `#mt-o-cha` lists only valid parents and is hidden for year goals; `-sang-ao` → C-29; `-sang-lt` opens `#o-them-lo-trinh` prefilled. Edit and Xóa (C-28) in dialog edit mode. Expansion state is local.

**S-08**: `#cham-pin` filled dots, `#ban-phim-pin` and hardware digits; `#nut-mo-khoa` enabled at 6 digits → C-31. `#nut-quen-pin` → recovery dialog, `#o-nhap-ma-khoi-phuc`, `#kp-mo` → C-34, then new PIN entry.

**S-09 to S-11**: `#o-viet-nhat-ky` autosave → C-36; review lists → C-35, C-37; `#nut-khoa-lai` → C-32; `#nut-luu-sua-cu` → C-36; `#nut-huy-sua-cu` discards. Subtitle on S-09 becomes "Mã hóa và chỉ lưu trên các máy của bạn." The review column is visible on desktop and toggled by `.nut-xem-lai-dt` on the phone.

**S-12**: `#cd-thuong-pomo`, `#cd-phat-qua-han`, `#cd-phat-pomo`, `#cd-cong-tac-buoi-khuya` → C-40. `#cd-doi-pin` → C-33. `#cd-tao-ma-khoi-phuc` → PIN prompt → C-33 recovery; both disabled until a PIN exists. `#cd-ma-qr` live pairing QR → C-41. `#cd-quet-qr` → C-42. `.dong-thiet-bi` from C-44 (name, type icon, connected/lost, last sync); "Gỡ" → C-43. The device's own name, default the OS device name, is editable beside the QR. Copy changes: "Mã hóa đầu cuối · hai máy chung Wi-Fi và cùng mở app là tự đồng bộ".

**Removed from the mockup as "Not doing"**: `#qr-gia-lap` (pairing happens on successful scan). All sample content. Nothing else is removed: the Owner wants every page.

## 10. API (suggested)

No HTTP server API exists. These are in-process commands from the UI to the local core. Errors are typed: `VALIDATION`, `NOT_FOUND`, `CONFLICT`, `LOCKED` (diary locked), `AUTH_FAILED`, `RATE_LIMITED` (with seconds), `UNSUPPORTED`, `IO`, `NETWORK`, `VERSION`. Caller is always the Owner's UI.

| ID | Command | Input → Output | Errors | UC | Screens |
|---|---|---|---|---|---|
| C-00 | `task.list` | → quadrants, inbox, done (paged by 50), pending penalties | | 01-04 | S-01 |
| C-01 | `task.create` | title → task | VALIDATION | 01 | S-01 |
| C-02 | `task.update` | id, fields → task | VALIDATION, NOT_FOUND | 02 | S-01 |
| C-03 | `task.move` | id, quadrant, due_at?, position → task (actual quadrant) | VALIDATION | 01 | S-01 |
| C-04 | `task.complete` | id → task | NOT_FOUND | 03 | S-01 |
| C-05 | `task.restore` | id, quadrant?, due_at? → task | VALIDATION | 03 | S-01 |
| C-06 | `penalty.serve` | id → penalty | CONFLICT if not pending | 04 | S-01 |
| C-07 | `task.delete` | id | NOT_FOUND | 02 | S-01 |
| C-08 | `smallTask.create` | title → item | VALIDATION | 05 | S-02 |
| C-09 | `smallTask.update` | id, fields → item | VALIDATION | 05 | S-02 |
| C-10 | `smallTask.setDone` / `undoLastTick` | id, done / none → list | CONFLICT nothing to undo | 05 | S-02 |
| C-11 | `smallTask.reorder` | id, new position → list | NOT_FOUND | 05 | S-02 |
| C-12 | `smallTask.delete` | id | NOT_FOUND | 05 | S-02 |
| C-13 | `timer.start` / `pause` / `resetPhase` / `get` | → timer_state, today's counters | | 06 | S-00, S-02 |
| C-14 | `timetable.import` | file → new timetable with draft events and warnings | UNSUPPORTED, VALIDATION, IO | 08 | S-03 |
| C-15 | `timetable.create` / `list` / `rename` / `delete` | → timetable(s) | CONFLICT when deleting active | 10 | S-03, S-13 |
| C-16 | `timetable.activate` | id → placement report | CONFLICT with invalid rows | 08, 10 | S-04, S-13 |
| C-17 | `event.save` | event → event, moved roadmap events | VALIDATION, CONFLICT | 09 | S-04 |
| C-18 | `event.delete` | id | NOT_FOUND | 09 | S-04 |
| C-19 | `category.list` / `save` | name, color → category | CONFLICT duplicate | 09 | S-04 |
| C-20 | `category.delete` | id | CONFLICT in use | 09 | S-04 |
| C-21 | `timetable.week` | → day parts, events, dates | NOT_FOUND no active | 11 | S-05 |
| C-22 | `roadmap.save` / `list` | item → item, placed, missing / items, time figures | VALIDATION | 12 | S-06 |
| C-23 | `roadmap.delete` | id | NOT_FOUND | 12 | S-06 |
| C-24 | `roadmap.place` | id → placed, missing | NOT_FOUND | 12 | S-06 |
| C-25 | `goal.tree` | → tree with progress | | 13 | S-07 |
| C-26 | `goal.save` | goal → goal | VALIDATION wrong parent level | 13 | S-07 |
| C-27 | `goal.setAchieved` | id, bool → goal | NOT_FOUND | 13 | S-07 |
| C-28 | `goal.delete` | id → number deleted | NOT_FOUND | 13 | S-07 |
| C-29 | `goal.toTask` | id → task | CONFLICT already exists | 13 | S-07 |
| C-30 | `diary.setup` | pin → recovery code (once) | VALIDATION, CONFLICT exists | 14 | S-14 |
| C-31 | `diary.unlock` | pin | AUTH_FAILED, RATE_LIMITED | 14 | S-08 |
| C-32 | `diary.lock` | | | 14 | S-09 |
| C-33 | `diary.changePin` / `newRecoveryCode` | old+new / pin → code | AUTH_FAILED, VALIDATION, RATE_LIMITED | 16 | S-12 |
| C-34 | `diary.recover` / `erase` | code, new pin / phrase, new pin | AUTH_FAILED, RATE_LIMITED, VALIDATION | 16 | S-08 |
| C-35 | `diary.list` | → dates, first lines (paged by 50) | LOCKED | 15 | S-09, S-10 |
| C-36 | `diary.save` | date, text → saved time | LOCKED, VALIDATION future date | 14, 15 | S-09, S-11 |
| C-37 | `diary.get` | date → text | LOCKED, NOT_FOUND | 15 | S-10 |
| C-40 | `settings.get` / `update` | fields → settings | VALIDATION | 06, 20 | S-02, S-12 |
| C-41 | `pair.offer` | → QR payload, expiry | NETWORK | 17 | S-12 |
| C-42 | `pair.accept` | QR payload, diary pin? → device | AUTH_FAILED, NETWORK, VERSION | 17 | S-12 |
| C-43 | `pair.revoke` | device id | NOT_FOUND | 17 | S-12 |
| C-44 | `sync.status` | → devices, state, last sync | | 18 | S-00, S-12 |
| C-45 | `backup.export` | password, path → file | VALIDATION, IO | 19 | S-15 |
| C-46 | `backup.restore` | file, password, confirm → summary | AUTH_FAILED, VERSION, IO | 19 | S-15 |

The core emits change events (data changed, phase ended, day changed, penalty created, sync status) so open screens refresh.

## 11. Initial data and migration

- Nothing is migrated. The old phone notes stay where they are; the app starts empty.
- The only external data is the school timetable, 5-10 subjects per semester, through UC-08. The school's site offers only a print view, so typical inputs are screenshots and "Save as PDF" output. Two layouts of Trường Đại học Nha Trang must be supported:
  - **Grid, "THỜI KHÓA BIỂU SINH VIÊN"**: columns Tiết, Thứ 2 … Thứ 7, Chủ nhật; rows tiết 1-5, an empty separator, tiết 6-10. A merged cell holds "<code> - <group>", the subject name (may wrap), "Phòng: <room>". Its row span gives the periods. Below is a section "Các học phần chưa xếp …", to be ignored.
  - **List, "THỜI KHÓA BIỂU"**: two rows per class. Row 1: Mã NH, Mã MH, Tên NH (subject), TC, Giáo viên. Row 2: STT, then T2..T7, CN with periods such as "3;4;5;", then Phòng and a date range. The range is ignored because timetables repeat weekly.
- Expected result for both layouts of the sample semester, 8 events: Thứ 3 tiết 6-7 Tiếng Anh B1.1 G3.205; Thứ 4 tiết 1-2 Mạng máy tính G8.104; Thứ 4 tiết 3-5 An ninh mạng G8.104; Thứ 5 tiết 1-3 Phân tích thiết kế hệ thống thông tin G8.104; Thứ 5 tiết 4-5 Mạng máy tính G8.104; Thứ 5 tiết 6-7 Tiếng Anh B1.1 G3.205; Thứ 6 tiết 1-3 Phát triển ứng dụng Web G8.205; Thứ 7 tiết 1-3 Học máy G3.103. (The unscheduled subject "Đồ án cơ sở ngành" is skipped.)
- Test fixtures: generate synthetic images and PDFs of both layouts with this data and no real student name or ID.
- `.ics`: weekly events by local weekday and time, de-duplicated across weeks. `.xlsx`/`.csv`: the list layout above, or headers Thứ, Bắt đầu, Kết thúc, Đầu việc, Ghi chú. Unreadable rows are listed in the result and can be added by hand.

## 12. Acceptance criteria

Defaults for all: clock at Wed 16/12/2026 13:00 local, night disabled.

### AC-01 (UC-01, BR-02)
Given an inbox task, When moved to Quan trọng with due 22/12 21:00, Then it is in `important` with that due and counts update.
### AC-02 (UC-01 E2/E3, BR-02)
Given the same task, When the dialog is cancelled or the due is 16/12 12:59, Then the task stays in `inbox`.
### AC-03 (UC-01 E4, BR-01, BR-02)
Given an inbox task, When moved to Quan trọng with due 18/12 07:00, Then it lands in `deadline`.
### AC-04 (UC-04, BR-01 boundary)
Given an `important` task due 22/12 21:00, When time is 19/12 20:59 Then it is still there; When 19/12 21:00 Then it is in `deadline` with the auto-push chip.
### AC-05 (BR-01)
Given a `delegated` task due tomorrow, When rules run, Then it does not move and never becomes overdue.
### AC-06 (UC-04, BR-03 boundary)
Given a `deadline` task due 23:59:00, Then at 23:59:00 it is not overdue and at 23:59:01 it shows "Quá hạn".
### AC-07 (UC-04, BR-04)
Given a default overdue penalty and an own penalty, When the task becomes overdue, Then exactly two pending penalties exist and the popup and banner show.
### AC-08 (BR-04)
Given AC-07, When the due is moved to the future and missed again, or the task is completed and restored, Then still exactly two penalties exist.
### AC-09 (UC-04)
Given one pending penalty, When "Để sau" Then the banner stays; When "Đã chịu phạt" Then it is `served` and the banner disappears.
### AC-10 (UC-04 E2/E3)
Given the app is closed at the due time and no penalty texts exist, When it starts later, Then the task is "Quá hạn" and no penalty exists.
### AC-11 (UC-02)
Given an `important` task, When its due is cleared, Then saving is refused; When link, note, reward and penalty are saved, Then they persist and 🎁 ⚡ show.
### AC-12 (UC-02 E2)
Given an overdue task with a pending penalty, When deleted and confirmed, Then the task disappears and the penalty stays pending.
### AC-13 (UC-03)
Given a task in `minor`, When ticked Then it is in the done area with "từ Không quan trọng lắm"; When "Hoàn lại" Then it returns to `minor`.
### AC-14 (UC-03 E1)
Given a done `important` task whose due has passed, When restored, Then it is in `deadline` and overdue.
### AC-15 (UC-05, BR-06)
Given tasks A done, B open, C done repeating, D open repeating, When 00:00 passes, Then the list is B, C open, D open, with a single row for D.
### AC-16 (UC-07, BR-07)
Given 6 small tasks with 5 ticked, When 00:00 passes, Then one default penalty for that date exists; Given all 6 ticked or an empty list, Then none.
### AC-17 (UC-07, BR-07)
Given one open small task and the app closed for 3 midnights, When started, Then 3 default penalties exist, dated per day, and an own penalty exists once.
### AC-18 (UC-05 E1)
Given A then B ticked, When Undo is pressed twice, Then B then A are unticked and Undo is disabled.
### AC-19 (UC-06, BR-08)
Given continuous mode and defaults, When Chạy and 130 minutes pass, Then 9 bells rang, 4 sessions and 100 minutes are recorded, the timer is idle and no small task was ticked.
### AC-20 (UC-06, BR-08)
Given stepwise mode, When one prep, work and rest elapse, Then the timer stops and the next Chạy starts `work` 2 without prep.
### AC-21 (UC-06, BR-08)
Given a work phase at 24:59, When "Quay lại", Then no session is recorded and 25:00 is shown paused.
### AC-22 (UC-06 E1/E2)
Given a running phase on Android with the screen off or the app process killed by the system, When the phase ends, Then an alarm sounds within 5 s, and on reopening the timer state is right.
### AC-23 (BR-09)
Given A and B unticked with A first, When a work phase ends, Then "Đang làm" is still A; When the Owner ticks A, Then it becomes B.
### AC-24 (BR-09)
Given a reward text and 5/6 ticked, When the sixth is ticked, Then the banner announces the reward; Given 5 sessions today, Then the counter reads 5/4.
### AC-25 (UC-09, BR-10 boundary)
Given Thứ 2 07:00–09:30, Then 09:30–11:00 is accepted, 09:29–11:00 is refused naming the conflict, and 11:00–12:00 is refused as outside a day part.
### AC-26 (BR-10)
Given night enabled, When Thứ 2 23:00–01:00 is saved, Then it is valid in Thứ 2's Khuya; Given night disabled, Then refused.
### AC-27 (UC-11, BR-11)
Given no evening event, Then Tối is one collapsed row; Given one evening event, Then it expands and the block's top and height match its time; the page has no editing control except "Chỉnh sửa thời khóa biểu".
### AC-28 (UC-08, BR-14)
Given a clean synthetic PDF and a screenshot (≥1000 px wide) of each NTU layout, When imported, Then the 8 events of section 11 appear with BR-14 times, all marked for review, with no network request.
### AC-29 (UC-08 E1/E2)
Given an image without a timetable, Then the error shows and no timetable is created; Given an imported overlap, Then "Xong" is blocked until fixed.
### AC-30 (UC-08)
Given `.ics`, `.xlsx` and `.csv` fixtures, When imported, Then rows match and unreadable rows are reported.
### AC-31 (UC-10)
Given timetable A active, When B is created and activated, Then A is listed unchanged with its creation date, and "Mở lại" makes A active again; closing the window or leaving S-03 changes nothing; deleting the active one is refused.
### AC-32 (UC-12, BR-12)
Given an empty week, When priority 3 with 120 minutes is placed, Then 3 non-overlapping sessions on 3 different weekdays exist, each inside one day part.
### AC-33 (UC-12 E1, BR-12)
Given only two free 120-minute gaps, When priority 3 is placed, Then 2 are placed and the message says 1 is missing.
### AC-34 (UC-12 E2, BR-12)
Given no free gap, Then 0 are placed, "Lịch của bạn đã full" shows and the item is kept.
### AC-35 (UC-10, BR-12)
Given 2 roadmap items, When a new timetable is activated, Then their sessions are placed there around its events, and the old timetable is untouched.
### AC-36 (UC-09 E2, BR-13)
Given a 🧭 event Thứ 3 13:00–15:00, When a manual event Thứ 3 14:00–16:00 is saved, Then it is saved and the 🧭 event moves to a free slot and is reported.
### AC-37 (UC-09 E3)
Given a category in use, When deleted, Then refused; after its events and items are removed, Then allowed.
### AC-38 (BR-16)
Given 19h50 fixed and 12h roadmap events, Then free time is 49h15.
### AC-39 (UC-13, BR-15)
Given a quarter goal with 3 week goals, When one is ticked, Then 33%; When all are ticked, Then 100% and the quarter goal is still unticked; with no week goals the bar is hidden.
### AC-40 (UC-13)
Given a week goal, When "→ Actually Output" is pressed twice, Then one inbox task exists; When that task is completed, Then the goal stays unticked.
### AC-41 (UC-13 E1)
Given a year goal with 1 child and 2 grandchildren, When deletion is confirmed, Then all 4 disappear.
### AC-42 (UC-14, BR-17)
Given a new PIN and a saved page, Then the text is found in no database, log or temporary file; after leaving the diary or 60 s in background the PIN is required.
### AC-43 (UC-14 E1, BR-18 boundary)
Given 4 wrong PINs, Then a fifth try is immediate; after the fifth failure, Then input is refused for 30 s even after restart, and the next failure gives 60 s.
### AC-44 (UC-14 E2)
Given writing begun on 16/12, When 00:00 passes, Then the text is saved under 16/12.
### AC-45 (UC-15)
Given an old page, When opened Then read-only; When edited and Hủy Then unchanged; When Lưu Then changed.
### AC-46 (UC-16)
Given a recovery code, When used, Then a new PIN is set and all pages open; When a new code is created, Then the old one fails.
### AC-47 (UC-16 E4)
Given the exact phrase typed, When erase is confirmed, Then no page remains and a new PIN works; with any other phrase nothing happens.
### AC-48 (BR-17)
Given a copy of the app's data files without the OS key store, When the correct PIN is supplied, Then the diary cannot be decrypted.
### AC-49 (UC-17, UC-18, BR-20)
Given two paired devices with different data, When synced, Then both hold identical data including diary pages, opened by the same PIN on both.
### AC-50 (UC-18, BR-20)
Given title changed on A and note changed on B while offline, Then both survive; Given the title changed on both, Then the later wins on both.
### AC-51 (UC-18, BR-20)
Given the same diary date edited on both while offline, When synced and unlocked, Then the page holds both texts with the separator, identically on both devices.
### AC-52 (BR-05)
Given a task ticked on time on an offline phone and a pending penalty on the laptop, When synced, Then the penalty is `voided`.
### AC-53 (UC-17, BR-21)
Given an unpaired device, an expired QR or a revoked device, When it connects, Then it is refused and receives no data.
### AC-54 (UC-17 E1, BR-21)
Given devices on different networks, Then no external host is contacted and the status is "Mất kết nối"; captured LAN traffic holds no plaintext.
### AC-55 (UC-18 E1/E2)
Given a connection cut mid-sync, When reconnected, Then data converges with no loss or duplicates; an incompatible version applies nothing.
### AC-56 (UC-17 E5, BR-19)
Given both devices have diaries, When paired with the scanner's PIN, Then all pages open with the QR device's PIN; When cancelled, Then nothing changed.
### AC-57 (UC-19, BR-22)
Given a backup, When restored on a fresh install, Then all data returns, and the diary opens with the recovery code and a new PIN.
### AC-58 (UC-19 E1, BR-22)
Given a wrong password or a damaged file, Then nothing changes; Given a local record newer than the backup, When restored, Then the local one stays.
### AC-59 (UC-20)
Given night on with one night event, When turned off, Then the event and the Khuya row stay and no new 🧭 event is placed there.
### AC-60 (UC-20)
Given a fresh install without internet, When started, Then every page works, shows no sample data and renders in the bundled font.
### AC-61 (section 8)
Given all flows above run, Then technical logs hold no titles, notes, diary text, PIN, codes or keys; served penalties remain stored.

## 13. Non-functional requirements

- Platforms: Windows 10 and later (x64); Android 10 and later. Other platforms are not supported.
- One user per installation; up to 10,000 tasks, 50 timetables and 10 years of diary with every screen opening in under 500 ms on a mid-range phone. App start under 3 s.
- Fully usable offline. The only network traffic is LAN sync between paired devices.
- Cost for the Owner and recipients: 0. No paid service.
- Privacy: no analytics, crash upload or update ping.
- Durability: writes are transactional; a crash loses at most 1 s of diary typing. Schema migrations keep existing data.
- Interface matches the mockup at desktop and phone widths. Keyboard and touch alternatives exist for drag and drop.
- Accessibility: labelled controls; state never shown by colour alone.

## 14. Scope

- **First version**: all 7 mockup pages; default and own penalties and rewards; timer with reliable Android alarm; import from file, PDF and image; several saved timetables; automatic roadmap placement; encrypted diary; QR pairing and LAN sync of everything; encrypted backup file; Windows installer and Android APK.
- **Later**: statistics dashboard; AI assistant with the user's own API key; sync across different networks or while the other device is off, through a third party; deadline reminders.
- **Not doing**: accounts, SaaS, subscriptions, multi-user or shared workspaces; hosted website; relays or borrowed networks; iPhone and Mac builds; "day off" button; automatic ticking of small tasks or goals; migration from the notes app; storing school periods.

## 15. Future direction

- **Gifting the app**: the Owner will give it to others free, "like WinRAR": install, use, own your data. Very likely. Each copy is independent. Implication: nothing owner-specific in the code, shareable installer files, safe in-place upgrades.
- **Third-party sync**: wanted if same-Wi-Fi sync becomes annoying. Likely. Implication: keep change exchange independent of transport, behind a `SyncTransport` interface, with payloads already end-to-end encrypted.
- **Dashboard statistics**: wanted later, undrawn. Likely. Implication: keep `focus_session`, `daily_completion`, `penalty_event` and task completion history from day one. Show no placeholder in the UI.
- **AI**: probable. Each user enters their own API key, stored only on their device. The Owner mentioned `.env`; use the OS key store instead, as Android has no `.env` and it is safer. Implication: reuse the secret store; the key is never synced or backed up. AI must be opt-in and must never read the diary by default.
- **Deadline reminders**: not needed now. Implication: the alarm module used by the timer should accept other alarms.
- **Users**: one per installation; no scaling need.

## 16. Technical requests and assumptions

### Locked stack (confirmed by the Owner)

- App shell: Tauri, for both Windows (`.exe`) and Android (`.apk`).
- Interface: Svelte + TypeScript, reusing the mockup's HTML and CSS.
- Core: Rust.
- Storage: SQLite, on the device.
- Reading text in timetable images: Tesseract.
- Android bell and key store: a small amount of Kotlin.
- Forbidden: FastAPI, PostgreSQL, Docker, and any other server or hosted backend. This overrides any default backend in /webnocode-tech.
- Only allowed change: the Android shell may become Capacitor if the U-01 spike fails.

### Hints for /webnocode-tech

- At-rest encryption covers diary pages and secrets only; other data relies on the OS account. Only the diary was asked to be locked.
- Crypto: XChaCha20-Poly1305 for diary and backup, Argon2id (64 MiB, 3 iterations) as KDF. Well-reviewed defaults.
- Discovery by mDNS/DNS-SD; transport is TLS 1.3 with certificates pinned from the QR. The QR also carries the IP address and port for networks that block mDNS.
- Merge by per-field last-writer-wins with a hybrid logical clock. Simple and convergent for one person.
- OCR: Tesseract with bundled Vietnamese data, plus table-line detection. Free and offline.
- PDF: read the text layer with positions first; OCR the page image when there is none.
- Android bell: exact alarm plus a high-priority notification channel with sound, and a foreground service while the timer runs. Windows: in-process timer with sound and a system notification; closing the window while the timer runs minimises to the tray.
- Sync on Android is foreground-only. Saves battery and matches "both apps open".
- "Be Vietnam Pro" is bundled instead of loaded from Google Fonts. Works offline with no outside request.
- Time: timestamps in UTC; days and deadlines evaluated in the device's current time zone.
- Installers are unsigned by a paid certificate; the APK uses one self-generated permanent signing key, kept out of the repository. Free; the Owner was told that installs may show a warning.
- Accessible drag alternative on desktop: the same `.chuyen-o` move buttons, shown on keyboard focus.
- Multi-day closure creates one Pomodoro penalty per missed day, following the Owner's rule literally.

## 17. Unresolved items

### U-01 Tauri on Android for all native needs
- Default: Tauri 2 with Kotlin plugins for exact alarms, key store, mDNS, camera scanning and screenshot blocking.
- Verify: before UC-01, build a spike APK proving an exact alarm with the screen off, LAN discovery and QR scanning on a real device or emulator, and check current Tauri mobile docs.
- Fallback: keep the same web UI and Rust core, and use Capacitor as the Android shell.
- Isolation: a `platform` interface (alarm, secrets, camera, discovery, file picker).

### U-02 Android exact-alarm permission
- Default: declare `USE_EXACT_ALARM` for API 33 and later and `SCHEDULE_EXACT_ALARM` for older versions, as the app is sideloaded and has a timer.
- Verify: read current Android docs before UC-06 and test on the latest two Android versions with battery saver on.
- Fallback: rely on the foreground service with a wake lock while the timer runs, and guide the user to the battery exemption setting.
- Isolation: `platform.alarm`.

### U-03 OCR accuracy on timetable screenshots
- Default: BR-14 with Tesseract.
- Verify: AC-28 fixtures plus versions at 75% scale and with a mouse pointer over the table.
- Fallback: keep every confidently read field, leave the others blank and marked for review, and show the hint "In lịch ra PDF rồi tải file sẽ đọc chính xác hơn". Never guess a weekday.
- Isolation: `TimetableParser` interface, one implementation per format.

### U-04 Networks that isolate devices
- Default: campus or guest Wi-Fi may block device-to-device traffic. After 10 s without a connection, show "Mạng này có thể chặn hai máy thấy nhau. Thử phát Wi-Fi từ điện thoại".
- Verify: test over an Android hotspot with the laptop joined to it.
- Fallback: backup file export and restore moves data by hand.
- Isolation: `SyncTransport`.
