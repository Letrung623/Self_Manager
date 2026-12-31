---
summary: Pomodoro — danh sách việc nhỏ hằng ngày (lặp, undo, sắp xếp), qua ngày lúc 00:00, đồng hồ chuẩn bị riêng, đồng hồ làm/nghỉ hai chế độ, chuông và thông báo, bộ đếm phiên trong ngày.
code: [crates/core/src/pomodoro/mod.rs, crates/core/src/settings/mod.rs, crates/core/src/service.rs, crates/app/src/platform.rs, crates/app/src/lib.rs, crates/app/src/commands.rs, ui/src/pages/PomodoroPage.svelte, ui/src/App.svelte, ui/src/mobile/MobileApp.svelte]
tables: [small_task, daily_completion, tick_undo, focus_session, timer_state, penalty_event, setting, meta]
related: [penalties.md, settings.md, mobile-android.md, ../data-model.md, ../commands.md]
---
# Pomodoro

## Mục đích

Đồng hồ tập trung (mặc định 4 × (25 làm + 5 nghỉ)) và một đồng hồ chuẩn bị riêng (mặc định 10 phút, chỉ
chạy khi người dùng chọn), đi kèm danh sách **việc nhỏ hôm nay** để chia nhỏ công việc. Đồng hồ **không bao giờ tự tick** việc nhỏ; chỉ người dùng tick.
Hết ngày còn việc chưa tick thì có thể bị phạt ([penalties.md](penalties.md)).

## Hành vi

**Thêm việc nhỏ.** Gõ vào `[data-id=o-them-viec-nho]` (placeholder "Gõ việc nhỏ rồi Enter, ví dụ: Viết
mục 3.3"), Enter hoặc "Thêm" `[data-id=nut-them-viec-nho]`. Chuỗi rỗng sau `trim` bị bỏ qua. Việc mới
xuống cuối danh sách, không lặp, `created_on` = hôm nay.

**Danh sách** `[data-id=danh-sach-viec-nho]` "Việc nhỏ hôm nay": mỗi dòng (`role=group`, `data-id` = id) có
tay nắm ⋮⋮, số thứ tự, checkbox, tên, chip "▶ đang làm" cho việc hiện tại, "🔁 hằng ngày", 🎁, ⚡, nút ↑ ↓,
nút "…". Rỗng: "Chưa có việc nhỏ nào hôm nay. Hãy thêm việc đầu tiên ở trên."
- **Tick / bỏ tick**: `smallTask_setDone`. Tick việc có thưởng riêng → toast "🎁 Thưởng: <text>".
- **Undo** "↶ Undo" `[data-id=nut-undo]` (tắt khi `can_undo = false`): hoàn tác lần tick/bỏ tick gần nhất
  **trong hôm nay trên máy này**, bấm lặp lại được tới khi hết; toast "Đã hoàn tác lần tick gần nhất".
- **Sắp xếp**: kéo dòng, các dòng khác trượt ra nhường chỗ (desktop) hoặc ↑ ↓; gọi `smallTask_reorder` với `after_id` (null = lên đầu).
- **Tùy chọn** "…" → dialog "Tùy chọn việc nhỏ": "Tên việc" `vn-tuy-chon-ten`, công tắc "🔁 Lặp lại hằng
  ngày" `vn-cong-tac-lap` ("Tự xuất hiện lại mỗi ngày, khỏi gõ lại."), "🎁 Thưởng" `vn-thuong`, "⚡ Phạt"
  `vn-phat`, "Lưu" `vn-luu`, "Xóa" `vn-xoa` → xác nhận "Xóa việc nhỏ" / "Bạn chắc chắn muốn xóa “<tên>”?"
  → toast "Đã xóa việc nhỏ".

**Dải thưởng** `[data-id=dai-phan-thuong]` chỉ hiện khi có `default_reward_pomodoro`: "🎁 Xong hết hôm nay
để nhận: **<text>**", hoặc khi `total > 0` và `done = total`: "Đã xong hết hôm nay, nhận thưởng: **<text>**";
kèm chip "<done>/<total> việc".

**Đồng hồ** `[data-id=khu-dong-ho]`: vòng tròn `dong-ho-tron` với chip pha ("Chuẩn bị", "Làm · phiên i/4",
"Nghỉ"), số mm:ss, dòng trạng thái ("còn lại" / "đang tạm dừng" / "chờ bấm Chạy"), khối "Đang làm"
`viec-dang-lam` (tên việc hiện tại hoặc "Chưa có việc nào").
- Chọn đồng hồ `[data-id=chon-phan]` (radiogroup trong `[data-id=chinh-thoi-luong]`): hai ô, bấm vào đâu trong ô
  cũng chọn ô đó, trừ con số. Ô "Chuẩn bị" (`phan-chuan-bi`) và ô "Làm + Nghỉ" (`phan-lam-nghi`, mặc định). Chạy, Tạm dừng, Quay lại
  dùng chung cho đồng hồ đang chọn.
  - Chưa có gì để mất (idle, hoặc không chạy mà còn đủ độ dài ở phiên 1 và không phải pha nghỉ) → chuyển ngay qua `timer_select`.
  - Đang dở → hỏi "Bỏ phần đang chạy?" / "Phần đang chạy dở sẽ bị bỏ và không được tính. Các phiên đã xong vẫn
    giữ nguyên." / nút "Bỏ và chuyển". Bấm Hủy thì ô đang chọn giữ nguyên, đồng hồ không đổi.
- Số phút nằm trong hai ô đó: `tl-chuan-bi`; "Làm" `tl-lam`, "Nghỉ" `tl-nghi`. Lưu khi blur/Enter qua
  `settings_update`; lỗi → toast và trả về giá trị cũ.
- Chọn "Chuẩn bị": thay phần chế độ bằng câu "Hết giờ thì đổ chuông rồi dừng. Bấm Chạy để vào phiên làm.".
- Chọn "Làm + Nghỉ": chế độ `[data-id=chon-che-do]`: radio "Liền mạch" (`che-do-lien-mach`, gợi ý "Tự chạy 4 phiên theo thứ
  tự danh sách, tự đổ chuông.") / "Ngắt quãng" (`che-do-ngat-quang`, "Hết mỗi vòng thì dừng, chọn việc tiếp
  rồi bấm Chạy.").
- Nút "↺ Quay lại" `nut-quay-lai` (tắt khi chưa chạy gì: idle, hoặc vừa chọn Chuẩn bị; toast "Đã quay lại đầu phiên"), "▶ Chạy" `nut-chay`
  (tắt khi đang chạy), "⏸ Tạm dừng" `nut-tam-dung` (chỉ bật khi đang chạy).
- Bộ đếm `[data-id=bo-dem-phien]`: 4 chấm + "Hôm nay: x/4 phiên · y phút tập trung". Header có chip
  `[data-id=chip-dem-pomo]` "⏱ x/4 phiên" (bấm để mở trang Pomodoro), desktop và điện thoại.
- UI đếm lùi cục bộ mỗi 250 ms từ `phase_ends_at`; tới 0 thì gọi lại core. Khi idle, số hiển thị là độ dài
  pha làm, chip "Làm · phiên 1/4".

## Quy tắc

- **BR-POM-01 (gốc BR-06) Qua ngày.** Việc nhỏ có trên danh sách một ngày D khi: lặp hằng ngày, hoặc không
  lặp và **chưa xong trước ngày D**. "Xong" của việc lặp tính theo đúng ngày; của việc không lặp là có bản
  ghi hoàn thành vào ngày ≤ D. Hệ quả lúc 00:00: chưa xong → ở lại đúng vị trí; xong + không lặp → biến
  khỏi danh sách; xong + lặp → hiện lại chưa tick, vẫn một dòng.
- **BR-POM-02 (gốc BR-07) Đóng ngày.** [`close_missed_days`](../../../crates/core/src/pomodoro/mod.rs) đóng
  từng ngày từ sau `meta.last_closed_date` tới hôm qua, theo thứ tự; lần chạy đầu coi hôm qua đã đóng.
  Mỗi ngày: tính việc còn mở (tạo ≤ ngày đó, chưa xoá trước/trong ngày đó, chưa xong) → tạo phạt
  (BR-PEN-04, BR-PEN-05), rồi ghi `last_closed_date`. Đồng thời xoá `tick_undo` của các ngày cũ. Chạy khi mở
  core, mỗi 60 giây, mỗi lần `smallTask_list`, sau merge. Có ngày được đóng → event `day_changed { today }`.
- **BR-POM-03 Undo.** Mỗi lần tick/bỏ tick làm **đổi** trạng thái thì ghi một dòng `tick_undo` (ngày, việc,
  trạng thái trước). Undo lấy dòng mới nhất của hôm nay, xoá nó và đặt lại trạng thái trước. Bảng này chỉ
  có trên máy, không đồng bộ.
- **BR-POM-04 (gốc BR-09) Việc đang làm** = việc chưa tick đầu tiên từ trên xuống trong danh sách hôm nay.
  Khi một pha làm kết thúc, phiên được gắn với việc đang làm lúc đó (`small_task_id`, `small_task_title`).
- **BR-POM-05 (gốc BR-08) Trình tự pha.** Có hai phần, chọn bằng BR-POM-14. **Chuẩn bị**: một pha `prep`, hết giờ thì đổ
  chuông, về `idle` và dừng, ở cả hai chế độ. **Làm + Nghỉ**: Chạy từ idle luôn bắt đầu bằng `work` vòng 1, qua 4 vòng
  `work` + `rest`, `cycle` 1..4. Hết `rest` của vòng 4 → về `idle` (cycle = 1). Chạy không bao giờ tự thêm `prep`. Chế độ lấy từ cài đặt lúc bấm
  Chạy, nhưng đổi chế độ giữa chừng cũng ghi ngay vào `timer_state.mode`.
  - `continuous`: các pha nối tiếp tự động; mỗi pha mới bắt đầu đúng lúc pha trước kết thúc (không trôi).
  - `stepwise`: work → rest tự nối; hết `rest` (vòng < 4) → trạng thái `waiting`, pha `work`, `cycle + 1`;
    bấm Chạy để tiếp.
  - Mặc định: 4 × (25 + 5) = 120 phút, 8 lần chuông, 4 phiên, 100 phút tập trung. Chuẩn bị: 10 phút, 1 lần chuông, 0 phiên.
- **BR-POM-06 Tạm dừng / chạy tiếp.** Tạm dừng lưu `remaining_ms`; Chạy từ `paused`/`waiting` đặt
  `phase_ends_at = now + remaining_ms`.
- **BR-POM-07 Quay lại.** Pha hiện tại về đủ độ dài và **tạm dừng**; không ghi phiên. Không áp dụng khi idle.
- **BR-POM-08 Bù thời gian.** Mọi thao tác đồng hồ gọi `reconcile_timer` trước: lần lượt kết thúc mọi pha có
  `phase_ends_at ≤ now` (kể cả khi app đã tắt), ghi phiên, rung chuông cho từng pha, rồi lưu trạng thái.
- **BR-POM-09 Phiên.** Chỉ pha `work` chạy hết mới tính một phiên: `focus_session.id = <run_id>:<cycle>`
  (ghi một lần), `minutes = max(1, phase_total_ms / 60000)`, `date` = ngày giờ máy lúc kết thúc pha.
  "Hôm nay: x/4" đếm phiên có `date` = hôm nay; mục tiêu cố định 4, x có thể vượt (5/4, chấm vẫn 4).
- **BR-POM-10 Thời lượng.** Chuẩn bị 0–60, làm 1–180, nghỉ 1–60 phút; ô để trống thì trở về số cũ, không lưu. Đổi khi đồng hồ đang `waiting` hoặc
  `paused` mà chưa chạy (còn đủ độ dài) → áp ngay cho pha hiện tại; còn lại áp từ pha sau cùng loại.
  Đặt chuẩn bị = 0 khi `prep` đang như vậy → về `idle`; chuẩn bị = 0 thì cũng không chọn được (BR-POM-14).
- **BR-POM-11 Chuông và thông báo** ([`NotifyAlarm`](../../../crates/app/src/platform.rs)):
  - Windows: mỗi pha kết thúc, phát tiếng chuông WAV tự sinh (3 giây, qua Windows, kêu cả khi cửa sổ ẩn
    xuống khay) và một thông báo: prep "Hết giờ chuẩn bị" / "Bấm Chạy để bắt đầu phiên làm việc."; work
    "Xong phiên làm việc!" / "Nghỉ ngắn một chút nhé."; rest "Hết giờ nghỉ" / "Sẵn sàng cho vòng tiếp theo.".
  - Android: khi chạy, core tính trước mọi mốc kết thúc pha còn lại (chuẩn bị: chỉ mốc của nó; continuous: tới hết vòng 4;
    stepwise: tới hết `rest` hiện tại) và hẹn thông báo hệ thống `allow_while_idle` cho từng mốc: "⏱ Hết giờ Pomodoro"
    / "Mở Self Manager để sang vòng tiếp theo.". Tạm dừng/Quay lại/đổi phần huỷ các mốc chưa tới. Không phát chuông riêng.
  - Vòng nền 1 giây trong [lib.rs](../../../crates/app/src/lib.rs) gọi `timer_get` nên pha kết thúc
    trong khoảng 1 giây cả khi không mở trang Pomodoro.
- **BR-POM-12 Giới hạn chữ.** Tên việc nhỏ 1–200 ký tự; thưởng, phạt ≤ 300.

- **BR-POM-13 Ngày mới bắt đầu lại từ phiên làm đầu tiên.** `timer_state.day` ghi ngày của lần Chạy, Tạm dừng, Quay lại, chọn Chuẩn bị hoặc hết pha gần nhất. Đồng hồ đang
  `paused` hoặc `waiting` mà `day` cũ hơn hôm nay (hoặc trống, từ bản cũ) → về `idle` (phần Làm + Nghỉ), lần Chạy tới bắt đầu bằng `work` vòng 1. Pha đang
  `running` vắt qua 00:00 thì chạy tiếp. Kiểm tra trong `reconcile_timer`; có đổi thì phát `data_changed ["timer"]`.
- **BR-POM-14 Chọn phần.** Phần đang chọn không lưu riêng mà suy từ `timer_state`: `phase = prep` là Chuẩn bị, còn lại
  (kể cả `idle`) là Làm + Nghỉ. `timer_select`: phần đang chọn rồi → không đổi gì; khác → bỏ lượt hiện tại, không ghi phiên cho pha dở,
  giữ phiên đã xong, huỷ chuông đã hẹn, rồi về `waiting` + `prep` đủ độ dài (Chuẩn bị) hoặc `idle` (Làm + Nghỉ). Không tự chạy.
  Chuẩn bị = 0 phút → lỗi `prep_is_zero`. Việc hỏi trước khi bỏ là của UI, core không hỏi.

## Trạng thái & lỗi

Đồng hồ: `idle` → `running` ⇄ `paused`; `running` → `waiting` (stepwise) → `running`; `running` → `idle`
sau vòng 4 hoặc khi hết `prep`. Chọn Chuẩn bị: bất kỳ → `waiting` + `prep`; chọn Làm + Nghỉ khi đang ở `prep` → `idle`.
Pha: `work` → `rest` → `work` …; `prep` đứng riêng.

| Reason | Code | Thông báo |
|---|---|---|
| `small_task_not_found` | NOT_FOUND | "Không tìm thấy việc nhỏ này" |
| `after_small_task_not_found` | NOT_FOUND | "Không tìm thấy vị trí đích" |
| `nothing_to_undo` | CONFLICT | "Không còn thao tác tick nào trong hôm nay để hoàn tác" |
| `timer_already_running` | CONFLICT | "Đồng hồ đang chạy" |
| `timer_not_running` | CONFLICT | "Đồng hồ không đang chạy" |
| `timer_idle` | CONFLICT | "Đồng hồ đang ở trạng thái nghỉ" |
| `prep_is_zero` (`part`) | VALIDATION | "Hãy đặt thời gian chuẩn bị ít nhất 1 phút" |
| `invalid_prep_minutes` | VALIDATION | "Thời gian chuẩn bị phải từ 0 đến 60 phút" |
| `invalid_work_minutes` | VALIDATION | "Thời gian làm phải từ 1 đến 180 phút" |
| `invalid_rest_minutes` | VALIDATION | "Thời gian nghỉ phải từ 1 đến 60 phút" |

## Dữ liệu

- `small_task` (đồng bộ): `title`, `position`, `repeats_daily`, `reward`, `penalty`, `penalty_rev`,
  `created_on`, `deleted_on` (ngày, để đóng ngày cũ cho đúng), `deleted_at`.
- `daily_completion` (đồng bộ): `id = <small_task_id>:<YYYY-MM-DD>`, `date`, `done_at`; bỏ tick = xoá mềm.
- `focus_session` (đồng bộ): `ended_at`, `date`, `minutes`, `small_task_id`, `small_task_title`.
- `tick_undo` (chỉ trên máy): `seq`, `small_task_id`, `date`, `was_done`.
- `timer_state` (chỉ trên máy, một dòng `id = 1`): `run_id`, `status`, `phase`, `cycle`, `mode`,
  `phase_total_ms`, `phase_ends_at`, `remaining_ms`, `day` (0004). Phần đang chọn suy từ `phase` (BR-POM-14). Mỗi máy chạy đồng hồ riêng.
- `setting`: `prep_minutes` (10), `work_minutes` (25), `rest_minutes` (5), `timer_mode` (`continuous`),
  `default_reward_pomodoro`, `default_penalty_pomodoro`. `meta.last_closed_date`.

## Commands

| Command | Input | Trả về |
|---|---|---|
| `smallTask_list` | — | `SmallTaskList { date, items, total, done, current_id, can_undo, reward_text }` (đóng ngày trước) |
| `smallTask_create` | `{ title }` | `SmallTaskList` |
| `smallTask_update` | `{ id, patch: { title?, repeats_daily?, reward?, penalty? } }` | `SmallTaskList` |
| `smallTask_setDone` | `{ id, done }` | `SmallTaskList` |
| `smallTask_undoLastTick` | — | `SmallTaskList` |
| `smallTask_reorder` | `{ id, after_id? }` | `SmallTaskList` |
| `smallTask_delete` | `{ id }` | `SmallTaskList` |
| `timer_get` / `timer_start` / `timer_pause` / `timer_resetPhase` | — | `Timer { status, phase, mode, cycle, phase_total_ms, remaining_ms, phase_ends_at, sessions_today, focus_minutes_today, alarm_ready }` |
| `timer_select` | `{ part: "prep" \| "focus" }` | `Timer` |
| `settings_update` | `{ prep_minutes?, work_minutes?, rest_minutes?, timer_mode? }` | `Settings` |

Event: `timer_phase_ended { phase, timer }` mỗi pha kết thúc; `day_changed { today }`; `data_changed`
(`["pomodoro"]`, `["timer"]`).

## Giao diện

- Desktop: [PomodoroPage.svelte](../../../ui/src/pages/PomodoroPage.svelte) `[data-id=trang-pomodoro]`, menu
  `[data-id=menu-pomodoro]`. Esc đóng dialog tùy chọn.
- Điện thoại: tab "Pomodoro" nhúng cùng trang trong `[data-id=khung-pomodoro]`
  ([MobileApp.svelte](../../../ui/src/mobile/MobileApp.svelte)); dùng ↑ ↓ thay kéo thả, câu hướng dẫn kéo ⋮⋮ bị ẩn.
- Widget Android hiện số phiên hôm nay (xem [mobile-android.md](mobile-android.md)).

## Kiểm thử

- Rust [core_rules.rs](../../../crates/core/tests/core_rules.rs): `ac_15_rollover_list_state`,
  `ac_16_daily_penalty_only_if_open`, `ac_17_missed_midnights_each_closed_once`,
  `ac_19_continuous_run_120_minutes`, `ac_20_stepwise_stops_after_each_round`,
  `ac_21_reset_phase_records_nothing`, `a_new_day_starts_with_a_full_first_work_phase`,
  `a_preparation_rings_once_and_stops`, `switching_parts_drops_the_run_and_keeps_finished_sessions`,
  `a_preparation_of_zero_minutes_cannot_run`, `a_phase_running_over_midnight_goes_on`, `ac_23_and_ac_24_current_task_and_5_of_4`.
- UI [pages.test.ts](../../../ui/src/tests/pages.test.ts): "Pomodoro — drops a dragged row at the place of the target row",
  "starts on work and rest, and switches to preparation at once…", "asks before dropping a phase in progress…",
  "asks before leaving a later round…".
- Chưa có test tự động cho Undo (gốc AC-18) và cho chuông Android (gốc AC-22).
- App thật: [verify feature pomodoro](../../../.claude/skills/verify-self-manager/features/pomodoro.md).

## Ghi chú

- Không có nút "Dừng hẳn": về `idle` khi chạy hết vòng 4, hết giờ chuẩn bị, sang ngày mới (BR-POM-13), hoặc đổi phần (BR-POM-14). Quay lại chỉ đặt lại pha hiện tại.
- Đổi chế độ khi đang chạy không hẹn lại thông báo Android (chỉ hẹn lại khi Chạy hoặc khi một pha kết thúc).
- `alarm_ready` luôn `true`; app không kiểm hay giải thích khi quyền thông báo bị từ chối.
- Phiên ghi ngày theo lúc kết thúc pha, nên pha làm vắt qua 00:00 tính cho ngày mới.

**Lệch spec gốc** (`WebNOcode_ideas.md`):
- UC-06 E5: gốc muốn khi bị từ chối quyền thông báo thì chỉ dùng chuông trong app, giải thích một lần và có
  nút mở cài đặt hệ thống; code chưa làm.
- UC-07: gốc muốn đóng ngày đúng lúc 00:00; code dựa vào vòng 60 giây nên trễ tối đa khoảng 1 phút.
- BR-08: gốc cho lượt chạy từ idle mở đầu bằng pha chuẩn bị (130 phút, 9 chuông ở AC-19); code tách chuẩn bị thành đồng hồ riêng,
  người dùng tự chọn, nên lượt làm dài 120 phút, 8 chuông. Command `timer.select` không có trong hợp đồng gốc.
- BR-08: gốc nói "mọi pha kết thúc đều đổ chuông"; trên Android chỉ có thông báo hệ thống đã hẹn, không phát
  chuông riêng trong app.
