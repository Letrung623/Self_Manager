---
summary: Trang Cài đặt và bản ghi cài đặt chung — thưởng/phạt mặc định, tên hiển thị, buổi Khuya, thời lượng Pomodoro, hộp chào mừng lần đầu; cái nào đồng bộ, cái nào chỉ ở máy này.
code: [crates/core/src/settings/mod.rs, crates/core/src/service.rs, crates/core/src/util.rs, ui/src/pages/SettingsPage.svelte, ui/src/App.svelte, ui/src/mobile/MobileApp.svelte, ui/src/mobile/MoreScreen.svelte]
tables: [setting, timer_state, app_meta]
related: [reminders.md, penalties.md, pomodoro.md, timetable.md, roadmap.md, diary.md, backup.md, ai-reading.md, sync-pairing.md, update-errlog.md, mobile-android.md]
---
# Cài đặt

## Mục đích

Một chỗ để chỉnh những giá trị dùng chung cho cả app và là cửa vào các tính năng quản trị
(bảo mật nhật ký, sao lưu, AI, ghép máy, cập nhật). Lưu ngay khi đổi, không có nút "Lưu" chung.

## Hành vi

**Vào trang.** Desktop: menu "Cài đặt" (`menu-cai-dat`) → `trang-cai-dat`, tiêu đề "Cài đặt",
"Mọi thứ lưu trên máy, không cần tài khoản, không có máy chủ.". Điện thoại: tab "Thêm" ([`MoreScreen`](../../../ui/src/mobile/MoreScreen.svelte),
`trang-them`) → ô "Cài đặt" (`di-cai-dat`, dòng phụ "Thưởng phạt, buổi khuya, PIN, đồng bộ, AI, sao lưu") → cùng
[`SettingsPage`](../../../ui/src/pages/SettingsPage.svelte) trong khung điện thoại.

**Các mục, theo thứ tự trên trang:**

| # | Mục (`data-id`) | Nội dung | Chủ sở hữu |
|---|---|---|---|
| 1 | "Thưởng – Phạt mặc định" (`cd-thuong-phat`) | 3 ô: thưởng khi xong hết Pomodoro trong ngày (`cd-thuong-pomo`), phạt khi có việc Quá hạn ở ô Deadline (`cd-phat-qua-han`), phạt khi hết ngày chưa xong Pomodoro (`cd-phat-pomo`); placeholder "Để trống nếu không đặt" | [penalties.md](penalties.md), [pomodoro.md](pomodoro.md) |
| 2 | "Tạo giao diện của riêng bạn" (`cd-giao-dien`) | màu, nền, font, biểu tượng, trang trí; "Khôi phục mặc định" | [theme.md](theme.md) |
| 3 | "Thời gian làm việc & Tên" (`cd-thoi-gian`) | "Tên hiển thị" (`cd-ten-chu`, placeholder "Ví dụ: Trung"); công tắc "Mở rộng thời gian làm việc" (`cd-cong-tac-buoi-khuya`, "Thêm Buổi khuya 21:11–06:00 vào lưới lịch để Lộ trình xếp được ban đêm."); dòng cố định "Sáng 07:00–11:35 · Chiều 13:00–17:30 · Tối 18:30–21:00" | file này |
| 4 | "Nhắc nhở" (`cd-nhac-nho`) | công tắc nhắc lịch, số phút báo trước, công tắc nhắc hạn chót; Windows: chạy ngầm và tự mở cùng máy | [reminders.md](reminders.md) |
| 5 | "Đồng bộ nền" (`cd-dong-bo-nen`) | chỉ Android | [mobile-android.md](mobile-android.md) |
| 6 | "Cập nhật ứng dụng" (`cd-cap-nhat`) | chỉ Android | [update-errlog.md](update-errlog.md) |
| 7 | "Bảo mật Nhật ký" (`cd-bao-mat`) | "Đổi mã PIN" (`cd-doi-pin`), "Tạo mã" khôi phục (`cd-tao-ma-khoi-phuc`); tắt khi chưa có PIN, kèm "Vào mục Nhật ký để thiết lập mã PIN lần đầu." | [diary.md](diary.md) |
| 8 | "Sao lưu" (`cd-sao-luu`) | "Lưu bản dự phòng ra file", "Khôi phục từ file" | [backup.md](backup.md) |
| 9 | "Báo lỗi" (`cd-bao-loi`) | "Xuất báo cáo lỗi" | [update-errlog.md](update-errlog.md) |
| 10 | "Đọc ảnh bằng AI" (`cd-doc-anh-ai`) | khoá API | [ai-reading.md](ai-reading.md) |
| 11 | "AI có sẵn trên máy" (`cd-ai-tren-may`) | chỉ laptop | [ai-reading.md](ai-reading.md) |
| 12 | "Đồng bộ thiết bị" (`cd-dong-bo`) | tên máy, ghép QR, danh sách máy | [sync-pairing.md](sync-pairing.md) |

Thời lượng Pomodoro (chuẩn bị/làm/nghỉ) và chế độ chạy **không** nằm ở trang này mà ở trang Pomodoro, nhưng lưu chung bản ghi
cài đặt qua `settings.update` — xem [pomodoro.md](pomodoro.md).

**Lưu.** Ô chữ lưu khi rời ô (`blur`), công tắc lưu khi đổi. Giá trị không đổi thì không gọi core. Thành công: toast
"Đã lưu cài đặt"; lỗi: toast thông điệp lỗi. Sau khi lưu, khung app cập nhật tên ở góc trái.
Trang tải lại khi có `data_changed`, nhưng nếu đang gõ trong một ô chữ thì chỉ làm mới trạng thái nhật ký để không ghi đè chữ đang gõ.
Escape đóng mọi hộp của trang (đổi PIN, mã khôi phục, sao lưu) mà không lưu.

**Lần mở đầu tiên** ([`App.svelte`](../../../ui/src/App.svelte), [`MobileApp.svelte`](../../../ui/src/mobile/MobileApp.svelte)):
1. Khi khung app tải cài đặt mà `first_launch_done = false`, mở hộp "Chào bạn đến với Self Manager"
   (desktop `o-chao-mung`, điện thoại bottom sheet `sheet-chao-mung`), điền sẵn tên nếu đã có.
   Lời: "Mọi dữ liệu đều nằm trên máy của bạn, không cần tài khoản. Bạn muốn hiển thị tên gì ở góc trái?"
   (điện thoại: "… Bạn muốn được gọi là gì?"). Ô "Ví dụ: Trung (có thể bỏ qua)" (điện thoại `o-ten-chao`).
2. "Bắt đầu" (điện thoại `nut-bat-dau`; desktop cả phím Enter) → `settings.update {owner_name: tên đã cắt hoặc null, first_launch_done: true}`.
3. "Bỏ qua" (điện thoại `nut-bo-qua-chao`), ✕, hoặc đóng sheet → chỉ `{first_launch_done: true}`, tên giữ nguyên.
4. Lưu lỗi thì toast lỗi và hộp vẫn mở.

**Tên hiển thị.** Desktop: thanh bên hiện "Self Manager" và dưới đó tên (nếu có). Điện thoại hiện logo, không hiện tên.

## Quy tắc

- **BR-SET-01 Một bản ghi cài đặt.** Mỗi khoá là một dòng `setting(id = khoá, value = JSON)`. Khoá thiếu hoặc giá trị sai kiểu
  thì dùng mặc định ([`load_settings`](../../../crates/core/src/settings/mod.rs)):

  | Khoá | Kiểu | Mặc định | Giới hạn |
  |---|---|---|---|
  | `owner_name` | chữ / null | null | ≤ 60 ký tự |
  | `default_reward_pomodoro` | chữ / null | null | ≤ 300 |
  | `default_penalty_overdue` | chữ / null | null | ≤ 300 |
  | `default_penalty_pomodoro` | chữ / null | null | ≤ 300 |
  | `night_enabled` | bool | false | — |
  | `prep_minutes` | số nguyên | 10 | 0–60 |
  | `work_minutes` | số nguyên | 25 | 1–180 |
  | `rest_minutes` | số nguyên | 5 | 1–60 |
  | `timer_mode` | `continuous` / `stepwise` | `continuous` | giá trị lạ đọc thành `continuous` |
  | `first_launch_done` | bool | false | — |
  | `remind_events`, `remind_deadlines` | bool | true | — ([reminders.md](reminders.md)) |
  | `remind_events_minutes` | số nguyên | 15 | 1–180 |
  | `active_timetable_id` | chữ / null | null | do [timetable.md](timetable.md) ghi, không có trong `Settings` |

- **BR-SET-02 Vá từng phần** (`SettingsPatch`). Chỉ khoá có mặt mới đổi; khoá lạ bị từ chối (`invalid_input`). Với chữ: `null` xoá,
  chuỗi được chuẩn hoá NFC và cắt khoảng trắng, chuỗi rỗng = null ([`clean_optional_text`](../../../crates/core/src/util.rs)).
  Các khoá trong một lần vá được ghi trong cùng giao dịch: một khoá sai thì không khoá nào được lưu.
  Mỗi lần ghi đóng dấu phiên bản cho cột `value` (để đồng bộ gộp theo khoá).
- **BR-SET-03 Thời lượng Pomodoro áp ngay cho pha chưa chạy.** Sau khi vá, nếu đồng hồ đang `waiting`, hoặc `paused` mà chưa trôi giây nào
  của pha (`remaining = total`), thì pha hiện tại nhận độ dài mới; riêng chuẩn bị đặt về 0 thì
  đồng hồ về `idle`. Đổi `timer_mode` ghi cả `timer_state.mode`. Chi tiết ở [pomodoro.md](pomodoro.md).
- **BR-SET-04 (gốc UC-20) Buổi Khuya.** Bật: Khuya 21:11–06:00 trở thành buổi hợp lệ cho sự kiện, Lộ trình xếp được vào đó, và tính vào
  tổng giờ. Tắt: không xoá sự kiện nào; sự kiện đêm còn đó nhưng mang lỗi `outside_day_part`, hàng Khuya vẫn hiện trên lưới desktop khi còn
  sự kiện, Lộ trình không xếp thêm vào đêm, số giờ bỏ qua sự kiện đêm. Xem [timetable.md](timetable.md), [roadmap.md](roadmap.md).
- **BR-SET-05 (gốc UC-20) Chào mừng một lần.** Hộp chào mừng hiện khi `first_launch_done = false`; cả "Bắt đầu" lẫn "Bỏ qua" đều đặt nó `true`.
  Vì `setting` đồng bộ, máy mới ghép với máy đã qua bước này sẽ không hỏi lại sau lần đồng bộ đầu.
- **BR-SET-06 Đồng bộ và cục bộ.** Toàn bộ bảng `setting` (mọi khoá ở BR-SET-01) **đồng bộ** giữa các máy đã ghép và **nằm trong file sao lưu**.
  Chỉ ở máy này (không đồng bộ, không sao lưu): tên máy `app_meta.device_name` (đổi ở mục "Đồng bộ thiết bị"), AI cài sẵn đã chọn
  `app_meta.ai_agent`, công tắc `app_meta.background_sync` và `app_meta.auto_update` (Android), công tắc `app_meta.run_in_background` (Windows), bộ đếm sai PIN (`ai_attempt`, nhật ký),
  trạng thái đồng hồ `timer_state`, phiên bản giao diện `theme_version`. Khoá API AI đồng bộ nhưng không sao lưu ([ai-reading.md](ai-reading.md)).
- **BR-SET-07 Sau khi lưu** core phát `data_changed` cho `settings`, `timer`, `timetable`, `roadmap`, `pomodoro` để các trang liên quan tải lại.

## Trạng thái & lỗi

| Mã / reason (`field`) | Thông điệp |
|---|---|
| `VALIDATION` / `text_too_long` (`owner_name`, `default_*`) | "Nội dung không được vượt quá 60 ký tự" / "… 300 ký tự" |
| `VALIDATION` / `invalid_prep_minutes` | "Thời gian chuẩn bị phải từ 0 đến 60 phút" |
| `VALIDATION` / `invalid_work_minutes` | "Thời gian làm phải từ 1 đến 180 phút" |
| `VALIDATION` / `invalid_rest_minutes` | "Thời gian nghỉ phải từ 1 đến 60 phút" |
| `VALIDATION` / `invalid_remind_events_minutes` | "Thời gian báo trước phải từ 1 đến 180 phút" |
| `VALIDATION` / `invalid_input` | "Dữ liệu đầu vào không hợp lệ: …" (khoá lạ, sai kiểu) |

## Dữ liệu

- `setting(id, value, created_at, updated_at, updated_by, deleted_at, versions, local_seq)` — xem [../data-model.md](../data-model.md).
- Ghi phụ: `timer_state` (`mode`, `phase_total_ms`, `remaining_ms`) theo BR-SET-03.
- Đọc phụ: `app.state` → `{today, weekday, iso_week, platform}` (`windows` / `android`) cho tiêu đề ngày và để UI biết đang trên điện thoại.

## Commands

`settings.get` → `Settings`; `settings.update {patch}` → `Settings` sau khi lưu; `app.state`.
Các mục khác dùng command của file sở hữu (diary.*, backup.*, ai.*, pair.*, device.rename, update_*, backgroundSync_*, background_*, errors_export, theme.*).

## Giao diện

`trang-cai-dat`, `cd-thuong-phat` (`cd-cot-thuong`, `cd-cot-phat`, `cd-thuong-pomo`, `cd-phat-qua-han`, `cd-phat-pomo`), `cd-thoi-gian`
(`cd-ten-chu` là `id`, `cd-dong-buoi-khuya`, `cd-cong-tac-buoi-khuya`, `cd-dong-cac-buoi`), `cd-nhac-nho`, `cd-dong-bo-nen`, `cd-cap-nhat`, `cd-bao-mat`,
`cd-sao-luu`, `cd-bao-loi`, `cd-doc-anh-ai`, `cd-ai-tren-may`, `cd-dong-bo`. Chào mừng: `o-chao-mung` (desktop), `sheet-chao-mung`,
`o-ten-chao`, `nut-bo-qua-chao`, `nut-bat-dau` (điện thoại). Thêm: `trang-them`, `di-cai-dat`.
Khác biệt điện thoại: không có mục 11; mục 5 chỉ có ở Android.

## Kiểm thử

- Rust: [`core_rules.rs`](../../../crates/core/tests/core_rules.rs) dùng `settings_update` trong nhiều ca (`ac_26_and_ac_59_night_events` cho Khuya,
  `ac_19_continuous_run_120_minutes`, `ac_20_stepwise_stops_after_each_round` cho thời lượng và chế độ); [`contracts.rs`](../../../crates/app/tests/contracts.rs) `contract_timetable_roadmap_goals_settings`.
- UI: [`pages.test.ts`](../../../ui/src/tests/pages.test.ts) "App shell: shows the first-run welcome as a named modal dialog";
  [`mobile.test.ts`](../../../ui/src/tests/mobile.test.ts) "Phone navigation", "Self-update switch", "Background sync switch".
- App thật: chưa có file verify riêng cho Cài đặt; mỗi mục con dùng file verify của tính năng sở hữu
  ([ai-reading](../../../.claude/skills/verify-self-manager/features/ai-reading.md),
  [diary](../../../.claude/skills/verify-self-manager/features/diary.md),
  [device-pairing](../../../.claude/skills/verify-self-manager/features/device-pairing.md),
  [phone-shell](../../../.claude/skills/verify-self-manager/features/phone-shell.md)).

## Ghi chú

- Khoá `first_launch_done` đồng bộ nên không phải "lần đầu trên máy này" mà là "lần đầu của người dùng" trên các máy đã ghép.
- Ô chữ lưu `ownerName || null`; core cũng tự đổi chuỗi toàn khoảng trắng thành null.
- Lệch spec gốc:
  - Spec gốc (UC-20) đặt cả thời lượng Pomodoro ở S-12; code để chúng ở trang Pomodoro.
  - Spec gốc không có ba khoá `remind_*` ([reminders.md](reminders.md)).
  - Spec gốc không có `first_launch_done`; code thêm khoá này (đồng bộ) để nhớ đã chào.
  - Tiêu đề mục là "Thời gian làm việc & Tên" và công tắc tên "Mở rộng thời gian làm việc" thay cho "buổi khuya".
