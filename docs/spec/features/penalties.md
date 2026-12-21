---
summary: Hình phạt và phần thưởng tự đặt — phạt mặc định và phạt riêng cho việc quá hạn và danh sách Pomodoro, chịu phạt, huỷ phạt sau sync, mục "Thưởng – Phạt mặc định" trong Cài đặt.
code: [crates/core/src/penalties/mod.rs, crates/core/src/tasks/mod.rs, crates/core/src/pomodoro/mod.rs, crates/core/src/sync/merge.rs, crates/core/src/settings/mod.rs, crates/core/src/service.rs, ui/src/pages/ActuallyOutputPage.svelte, ui/src/mobile/TodayScreen.svelte, ui/src/pages/SettingsPage.svelte]
tables: [penalty_event, setting, task, small_task, daily_completion]
related: [actually-output.md, pomodoro.md, settings.md, sync-pairing.md, backup.md, ../data-model.md]
---
# Thưởng – Phạt

## Mục đích

Tạo áp lực kỷ luật bằng hình phạt/phần thưởng **dạng chữ tự do** do chính người dùng đặt. App không
cưỡng chế gì: nó ghi lại một sự kiện phạt (`penalty_event`), nhắc người dùng, và chờ họ tự xác nhận
"Đã chịu phạt". Phần thưởng chỉ là lời nhắc (toast, dải trên trang Pomodoro), không lưu sự kiện.

## Hành vi

**Bốn loại phạt** (`PenaltyKind`):

| `kind` | Khi nào tạo | Văn bản lấy từ | `id` (tất định) |
|---|---|---|---|
| `task_default` | Việc ở Deadline lần đầu bị quét thấy Quá hạn | `setting.default_penalty_overdue` | `task_default:<task_id>` |
| `task_own` | Như trên | `task.penalty` của việc | `task_own:<task_id>` |
| `pomodoro_default` | Đóng một ngày còn ≥ 1 việc nhỏ chưa tick | `setting.default_penalty_pomodoro` | `pomodoro_default:<YYYY-MM-DD>` |
| `small_task_own` | Đóng một ngày mà việc nhỏ đó chưa tick | `small_task.penalty` | `small_task_own:<small_task_id>:<penalty_rev>` |

**Luồng phạt việc quá hạn.** 1. Luật ([`evaluate_rules`](../../../crates/core/src/tasks/mod.rs)) quét
việc chưa xong ở ô `deadline` có `now > due_at`, theo `due_at` tăng dần. 2. Với mỗi việc: nếu phạt
mặc định khác rỗng → tạo `task_default`; nếu phạt riêng khác rỗng → tạo `task_own`. Cả hai cùng áp.
3. Core phát event `penalty_created`. 4. UI tải lại, popup và dải phạt hiện lên.
Không có câu phạt nào → chỉ có chip "Quá hạn", không tạo gì.

**Luồng phạt Pomodoro.** Khi đóng ngày (xem [pomodoro.md](pomodoro.md)): nếu ngày đó còn việc nhỏ chưa
tick thì tạo một `pomodoro_default` cho ngày đó (khi có câu phạt mặc định), và một `small_task_own`
cho mỗi việc nhỏ chưa tick có phạt riêng. `source_title` của phạt mặc định là
"chưa xong danh sách Pomodoro ngày dd/MM"; của phạt riêng là tên việc nhỏ. `created_at` = mốc 00:00
ngày kế tiếp (không phải lúc quét), `for_date` = ngày bị đóng.

**Popup "⚡ Hình phạt đã kích hoạt"** (desktop `[data-id=o-phat-kich-hoat]`, điện thoại sheet `sheet-phat`):
- Mở khi danh sách phạt chờ có id chưa từng thông báo kể từ lúc app chạy (bộ nhớ `knownPenaltyIds`
  cấp module: rời trang rồi quay lại không báo lại; mở lại app thì mọi phạt đang chờ được báo lại).
- Nội dung: có `due_at` → "“<tên việc>” đã quá hạn lúc **dd/MM HH:mm**."; không có → `source_title`
  (desktop) hoặc lý do (điện thoại). Rồi nhãn "Hình phạt của bạn" + văn bản phạt, "Còn N hình phạt nữa."
  nếu hàng đợi > 1 (desktop), và câu "Phạt chỉ kích hoạt 1 lần cho việc này, tới khi bạn làm xong hoặc
  tự xóa việc."
- "Để sau" (`pk-de-sau` / `sp-de-sau`), ✕ hoặc Esc chỉ đóng popup. "Đã chịu phạt" (`pk-da-chiu` /
  `sp-da-chiu`) gọi `penalty_serve`, toast "Đã ghi nhận: bạn đã chịu phạt", bỏ phạt đó khỏi hàng đợi.
- Phạt bị huỷ do sync hoặc đã chịu trên máy khác thì tự rơi khỏi hàng đợi ở lần tải lại sau.

**Dải "Đang chịu phạt"** (desktop `[data-id=dai-dang-chiu-phat]`, điện thoại `[data-id=the-dang-chiu-phat]`):
hiện khi còn ≥ 1 phạt `pending`, luôn là phạt **cũ nhất** (`created_at` tăng dần). Desktop:
"⚡ Đang chịu phạt: **<text>** · vì “<tên>” quá hạn" (phạt `pomodoro_default`: "· vì <source_title>"),
"(+N hình phạt khác)", nút "Chi tiết" `nut-xem-phat` (mở popup cho đúng phạt này) và "✓ Đã chịu phạt"
`nut-da-chiu-phat`. Điện thoại: chạm cả dải để mở sheet.

**Phần thưởng.**
- Thưởng riêng của việc (`task.reward`): khi đánh dấu xong, toast "🎁 Thưởng: <text>".
- Thưởng riêng của việc nhỏ (`small_task.reward`): khi tick xong, toast "🎁 Thưởng: <text>".
- Thưởng mặc định Pomodoro (`setting.default_reward_pomodoro`): dải trên trang Pomodoro, xem [pomodoro.md](pomodoro.md).

**Cài đặt "Thưởng – Phạt mặc định"** (`[data-id=cd-thuong-phat]`, phụ đề "Tự động áp dụng, không cần
gắn từng việc"): ba ô, lưu khi rời ô (blur) qua `settings_update`, placeholder "Để trống nếu không đặt":
- 🎁 "Khi xong hết danh sách Pomodoro trong ngày" `cd-thuong-pomo` → `default_reward_pomodoro`.
- ⚡ "Khi có việc Quá hạn ở ô Deadline" `cd-phat-qua-han` → `default_penalty_overdue`.
- ⚡ "Khi hết ngày chưa xong danh sách Pomodoro" `cd-phat-pomo` → `default_penalty_pomodoro`.

## Quy tắc

- **BR-PEN-01 (gốc BR-04) Phạt việc: mặc định VÀ riêng, mỗi loại một lần.** `id` tất định theo việc nên
  mỗi việc có tối đa một `task_default` và một `task_own` trong cả đời, kể cả khi đổi hạn, trễ lần nữa,
  hay xong rồi hoàn lại (`insert_if_absent` bỏ qua nếu id đã có, kể cả đã `served`/`voided`).
- **BR-PEN-02 Văn bản là bản chụp.** Câu phạt và `source_title` được chép vào sự kiện lúc tạo; sửa câu phạt
  hay tên việc về sau không đổi sự kiện cũ. Câu chỉ có khoảng trắng coi như rỗng.
- **BR-PEN-03 Xong/xoá không gỡ phạt.** Hoàn thành hoặc xoá việc không đổi phạt `pending` đã tạo.
- **BR-PEN-04 (gốc BR-07) Phạt Pomodoro theo ngày.** Một `pomodoro_default` cho mỗi ngày bị đóng còn việc
  chưa tick; danh sách rỗng hoặc tick hết → không phạt. Mỗi ngày bỏ lỡ (app tắt qua nhiều nửa đêm) được
  xét riêng, theo thứ tự.
- **BR-PEN-05 Phạt riêng việc nhỏ theo bản sửa.** `small_task_own` dùng `penalty_rev`: mỗi lần **đổi** câu
  phạt của việc nhỏ, `penalty_rev` tăng 1 → có thể phạt lại. Không đổi câu thì cả đời chỉ phạt một lần
  (cả với việc lặp hằng ngày).
- **BR-PEN-06 Trạng thái một chiều.** `pending` → `served` (người dùng) hoặc `pending` → `voided` (hệ thống,
  chỉ BR-PEN-07). `served`, `voided` là cuối.
- **BR-PEN-07 (gốc BR-05) Huỷ phạt sau merge.** Sau mỗi lần merge dữ liệu (sync LAN hoặc khôi phục sao lưu),
  core chạy luật rồi [`void_unearned_penalties`](../../../crates/core/src/sync/merge.rs):
  - phạt việc `pending` có `due_at` mà việc đã xong với `completed_at ≤ due_at` → `voided`;
  - phạt theo ngày `pending`: tính lại các việc nhỏ còn mở lúc hết ngày `for_date`; phạt riêng bị huỷ nếu việc
    đó không còn mở, phạt mặc định bị huỷ nếu không còn việc nào mở.
  Ví dụ: điện thoại tick xong lúc 22:00 (hạn 23:59) khi offline, laptop tạo phạt lúc 23:59:01; sau sync phạt bị huỷ.

## Trạng thái & lỗi

`pending` → `served` | `voided`.

| Reason | Code | Thông báo |
|---|---|---|
| `penalty_not_found` | NOT_FOUND | "Không tìm thấy hình phạt này" |
| `penalty_not_pending` | CONFLICT | "Hình phạt này đã được xử lý trước đó" |
| `text_too_long` (field `default_penalty_overdue`, …) | VALIDATION | "Nội dung không được vượt quá 300 ký tự" |

## Dữ liệu

Bảng `penalty_event` (đồng bộ): `kind`, `task_id` hoặc `small_task_id`, `source_title`, `text`, `due_at`
(phạt việc), `for_date` (phạt ngày), `state` (`pending|served|voided`), `served_at`, cùng cột chung.
DTO `Penalty` gộp `task_id`/`small_task_id` thành `source_id`. Câu mặc định nằm trong bảng `setting`
(đồng bộ giữa các máy). Câu riêng nằm ở `task.penalty`/`task.reward` và `small_task.penalty`/`small_task.reward`
(≤ 300 ký tự).

## Commands

| Command | Input | Ghi chú |
|---|---|---|
| `penalty_serve` | `{ id }` | Trả `Penalty` đã `served`; phát `data_changed ["tasks","penalties"]` |
| `task_list` | `{ done_cursor? }` | `pending_penalties` (cũ nhất trước) nằm trong kết quả |
| `settings_update` | `{ default_penalty_overdue?, default_penalty_pomodoro?, default_reward_pomodoro? }` | Rỗng → `null` |

Event: `penalty_created { penalties: Penalty[] }` khi luật việc, đóng ngày hay vòng nền tạo phạt mới.

## Giao diện

- Dải + popup: [ActuallyOutputPage.svelte](../../../ui/src/pages/ActuallyOutputPage.svelte),
  [TodayScreen.svelte](../../../ui/src/mobile/TodayScreen.svelte). Chỉ hai màn này hiển thị phạt, nên phạt
  Pomodoro tạo lúc nửa đêm chỉ hiện khi người dùng mở Actually Output.
- Cài đặt: [SettingsPage.svelte](../../../ui/src/pages/SettingsPage.svelte), khu `cd-thuong-phat`
  (cột `cd-cot-thuong`, `cd-cot-phat`); trên điện thoại vào qua tab "Thêm" → "Cài đặt".
- Không có màn lịch sử phạt đã chịu/đã huỷ.

## Kiểm thử

- Rust [core_rules.rs](../../../crates/core/tests/core_rules.rs): `ac_07_default_and_own_penalty_fire`,
  `ac_08_penalty_fires_once_per_task`, `ac_10_overdue_found_at_next_start`, `ac_12_delete_task_keeps_penalty`,
  `ac_16_daily_penalty_only_if_open`, `ac_17_missed_midnights_each_closed_once`, `p_01_p_02_p_03`
  (chịu phạt hai lần → CONFLICT).
- Rust [sync.rs](../../../crates/core/tests/sync.rs): `ac_52_late_sync_voids_penalty`, `late_sync_voids_penalty`,
  `penalty_is_voided_when_a_connection_is_replaced`.
- UI [pages.test.ts](../../../ui/src/tests/pages.test.ts): "announces each penalty once, also after leaving the page".
- App thật: chưa có file verify riêng; dùng [actually-output](../../../.claude/skills/verify-self-manager/features/actually-output.md)
  để dựng việc quá hạn.

## Ghi chú

- Phạt `small_task_own` có `due_at = null` và `kind` không bắt đầu bằng `pomodoro`, nên dải desktop/điện thoại
  ghi lý do là "“<tên việc nhỏ>” quá hạn" — câu chữ chưa hợp với phạt Pomodoro.
- Câu "Phạt chỉ kích hoạt 1 lần cho việc này…" hiện cả với phạt Pomodoro.
- Popup không tự mở trên trang khác; phạt chỉ được "báo" khi trang Actually Output tải danh sách.

**Lệch spec gốc** (`WebNOcode_ideas.md`):
- UC-04: gốc muốn một popup cho mỗi việc mới bị phạt, liệt kê mọi câu phạt của việc đó; code hiện từng
  phạt một, kèm số phạt còn lại.
- BR-05: gốc chỉ nói "sau sync"; code chạy huỷ phạt sau mọi merge, gồm cả khôi phục sao lưu.
