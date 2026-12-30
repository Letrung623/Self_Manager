---
summary: Nhắc trước giờ học/làm trong thời khoá biểu và trước hạn chót, trên Windows và Android; công tắc từng loại; app Windows chạy ngầm và tự mở cùng máy để nhắc được.
code: [crates/core/src/reminders/mod.rs, crates/core/src/service.rs, crates/core/src/settings/mod.rs, crates/app/src/background.rs, crates/app/src/lib.rs, crates/app/src/platform.rs, crates/app/src/phone.rs, crates/app/gen/android/app/src/main/java/app/selfmanager/android/Reminders.kt, ui/src/components/ReminderSettings.svelte]
tables: [setting, app_meta, event, category, task]
related: [timetable.md, actually-output.md, settings.md, pomodoro.md, mobile-android.md, sync-pairing.md, update-errlog.md, ../architecture.md]
---
# Nhắc nhở

## Mục đích

App báo cho bạn trước khi một sự kiện trong thời khoá biểu bắt đầu và trước khi một việc tới hạn chót, để không
phải mở app mới nhớ ra. Mỗi loại có công tắc riêng, mặc định đều bật.

## Hành vi

**Thông báo người dùng thấy:**

| Loại | Khi nào | Tiêu đề | Nội dung |
|---|---|---|---|
| Sự kiện | 15 phút trước giờ bắt đầu (đổi được) | "Sắp tới: Toán" | "13:00–15:00 · Phòng B201" (không có ghi chú thì chỉ có giờ) |
| Hạn chót | 1 ngày trước | "Còn 1 ngày: Nộp báo cáo" | "Hạn 17:00 ngày mai" |
| Hạn chót | 1 giờ trước | "Còn 1 giờ: Nộp báo cáo" | "Hạn 17:00 hôm nay" |

**Windows.** App phải đang chạy mới nhắc được, nên mặc định:

1. Đóng cửa sổ thì app ẩn xuống khay. Lần đầu có một thông báo: "Self Manager vẫn chạy ở khay" / "Để nhắc lịch cho bạn.
   Tắt trong Cài đặt nếu không cần.".
2. Đăng nhập Windows thì app tự mở, cửa sổ chính phóng to (vẫn còn thanh taskbar). Tự bạn mở app thì cửa sổ ở cỡ thường.
3. "Thoát" ở menu khay tắt app thật. "Mở Self Manager" ở khay, hoặc mở app lần nữa, hiện lại cửa sổ.

Công tắc "Chạy ngầm và tự mở cùng Windows" tắt cả hai việc: đóng cửa sổ là thoát (trừ khi còn ghi chú nổi trên màn hình, hoặc đồng hồ Pomodoro đang chạy,
xem [pomodoro.md](pomodoro.md)), và app không tự mở nữa (trừ khi còn ghi chú đang ghim).

**Android.** App giao trước các mốc nhắc cho hệ thống, nên điện thoại vẫn nhắc khi app đã đóng hoặc sau khi khởi động
lại máy. Chạm thông báo thì mở app. Cần quyền thông báo (app hỏi ở lần mở đầu).

Hai máy đã ghép thì **cả hai cùng nhắc**.

## Quy tắc

- **BR-REM-01 Sự kiện.** Nhắc mọi sự kiện của thời khoá biểu **đang dùng**, kể cả sự kiện do Lộ trình xếp, trước giờ bắt
  đầu `remind_events_minutes` phút. Bỏ qua sự kiện thiếu thứ, giờ hoặc đầu việc. Sự kiện sau 00:00 thuộc buổi Khuya của
  hôm trước (`start_min` ≥ 1440), nên nhắc vào ngày dương lịch kế tiếp.
- **BR-REM-02 Hạn chót.** Nhắc trước 1 ngày và 1 giờ, cho việc chưa xong, chưa xoá, ở ô Deadline, Quan trọng, Không quan
  trọng lắm. Không nhắc việc ở cột nhập nhanh và ô Nhờ người khác. Mốc của hạn chót cố định, không chỉnh được.
- **BR-REM-03 Mốc đã qua thì bỏ.** Việc tạo lúc còn 3 giờ chỉ có mốc 1 giờ. Đổi giờ thì nhắc theo giờ mới; xong hoặc xoá
  thì thôi nhắc.
- **BR-REM-04 Mỗi mốc một lần (Windows).** `reminders_due` trả các mốc nằm giữa lần kiểm tra trước
  (`app_meta.reminders_checked_at`) và bây giờ, rồi dời mốc kiểm tra tới bây giờ ở **mọi** lần gọi. Nhờ vậy khởi động lại
  không nhắc lặp, việc mới tạo không kêu mốc cũ, tắt rồi bật lại công tắc không kêu bù. Lần chạy đầu tiên không nhắc gì.
  Đồng hồ máy bị vặn lùi thì tính lại từ giờ mới.
- **BR-REM-05 Nhắc bù sau khi máy ngủ.** Mở máy lên thì nhắc các mốc bị lỡ mà sự kiện/hạn chót **còn ở phía trước**, mỗi
  việc chỉ mốc gần nhất, với thời gian còn lại thật: "Còn 3 giờ 40 phút: …". Trễ tới 60 giây vẫn ghi "1 giờ" / "1 ngày".
  "hôm nay", "ngày mai" tính theo lúc hiện thông báo; xa hơn thì ghi "dd/mm".
- **BR-REM-06 Hẹn trước (Android).** [`watch_reminders`](../../../crates/app/src/phone.rs) tính lại khi mở app và sau mỗi
  `data_changed`, `day_changed` (gom trong 500 ms): 14 ngày tới, tối đa 200 mốc gần nhất (Android cho mỗi app 500 báo
  thức). Danh sách không đổi thì không làm gì; đổi thì thay toàn bộ danh sách cũ. Thông báo đang hiện trên màn hình
  không bị gỡ. Sau khi khởi động lại máy, các mốc còn ở phía trước được hẹn lại; mốc lỡ lúc tắt máy thì bỏ.
- **BR-REM-07 Công tắc.** `remind_events`, `remind_deadlines` (mặc định bật) và `remind_events_minutes` (mặc định 15,
  1–180) nằm trong `setting` nên **đồng bộ** giữa các máy.
- **BR-REM-08 Chạy ngầm (chỉ Windows).** `app_meta.run_in_background` là của riêng từng máy, mặc định bật. Khi bật, registry
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` có giá trị `Self Manager` = `"<đường dẫn app>" --hidden`, được ghi lại mỗi lần
  mở app; khi tắt thì xoá, trừ khi còn ghi chú đang ghim ([notes.md](notes.md), BR-NOTE-23). Bản debug không bao giờ đụng registry. Gỡ app thì trình gỡ của Tauri xoá giá trị này; cập nhật thì giữ.
- **BR-REM-09 Cửa sổ khi Windows mở app.** `--hidden` nghĩa là "Windows mở lúc đăng nhập" (tên cũ, giữ lại vì đã nằm trong registry của
  các máy đã cài). Công tắc chạy ngầm bật → cửa sổ chính phóng to. Công tắc tắt mà app vẫn được mở vì ghi chú ghim → cửa sổ chính ở
  khay, chỉ hiện ghi chú; riêng lần chạy đầu của một phiên bản khác (`app_meta.last_run_version`) vẫn hiện cửa sổ để bạn biết đã
  cập nhật xong, vì bộ cập nhật mở lại app với đúng tham số cũ.

## Trạng thái & lỗi

| Mã / reason (`field`) | Thông điệp |
|---|---|
| `VALIDATION` / `invalid_remind_events_minutes` (`remind_events_minutes`) | "Thời gian báo trước phải từ 1 đến 180 phút"; ô số trở về giá trị đang lưu |
| `IO` / `autostart_failed` | "Không đổi được mục tự mở cùng Windows: <mã>"; công tắc giữ trạng thái cũ |

Giới hạn thật, không che được:

- **Windows**: máy tắt, đang ngủ, hoặc đã "Thoát" app thì không nhắc. Mở máy lên thì nhắc bù theo BR-REM-05.
- **Android**: 14 ngày không mở app thì hết nhắc, tới khi mở lại. Người dùng "Buộc dừng" app thì hệ thống huỷ mọi báo thức.
- Sửa lịch hay hạn chót trên máy tính thì điện thoại chỉ biết **sau khi đồng bộ**; trước đó vẫn nhắc theo giờ cũ.
- Hệ thống đang chặn thông báo thì không hiện gì. Thẻ "Nhắc nhở" cảnh báo "Thông báo đang bị tắt" (`cd-thong-bao-bi-tat`); Windows có nút "Mở Cài đặt" (`cd-mo-cai-dat-thong-bao`). Trạng thái đọc lại mỗi khi quay về app. Windows: đọc registry `PushNotifications\ToastEnabled` và mục riêng của app; Android: quyền thông báo.

## Dữ liệu

| Nơi | Khoá | Ý nghĩa |
|---|---|---|
| `setting` (đồng bộ) | `remind_events`, `remind_events_minutes`, `remind_deadlines` | BR-REM-07 |
| `app_meta` | `reminders_checked_at` | Đã nhắc tới lúc nào (ms), chỉ Windows |
| `app_meta` | `run_in_background` | `on` / `off`, chỉ Windows; chưa có = bật |
| `app_meta` | `background_notice_shown` | `1` = đã báo "vẫn chạy ở khay" |
| `app_meta` | `last_run_version` | Phiên bản của lần chạy trước |
| SharedPreferences `reminders` (Android) | `plan` | JSON danh sách mốc đã giao cho hệ thống |

Không thêm bảng. Đọc `event`, `category`, `timetable`, `task`.

## Commands

| Lệnh | Ghi chú |
|---|---|
| `settings.update {patch}` | Ba khoá ở BR-REM-07 |
| `background.status` | `{available, enabled, notifications_blocked}`; Android trả `available: false` |
| `background.set {enabled}` | Windows: ghi registry và `app_meta` |

Trong Rust: `CoreService::reminders_due` (Windows, vòng nền 1 giây gọi khi sang phút mới) và `CoreService::reminders_upcoming(horizon_ms)`
(Android). Lệnh plugin native: `phone|scheduleReminders`. App AI đổi được ba khoá cài đặt qua tool `update_settings` ([mcp.md](mcp.md)).

## Giao diện

Thẻ "Nhắc nhở" trong Cài đặt, cả hai vỏ (`cd-nhac-nho`):

| `data-id` | Điều khiển |
|---|---|
| `cd-cong-tac-nhac-lich` | Công tắc "Nhắc lịch trong thời khoá biểu" |
| `cd-nhac-truoc-phut` | Ô số "Báo trước (phút)", khoá lại khi công tắc trên tắt |
| `cd-cong-tac-nhac-han` | Công tắc "Nhắc hạn chót", "Trước 1 ngày và 1 giờ." |
| `cd-cong-tac-chay-ngam` | Công tắc "Chạy ngầm và tự mở cùng Windows", chỉ Windows |

## Kiểm thử

- Core: [`reminders.rs`](../../../crates/core/tests/reminders.rs) (mốc, chữ, công tắc, nhắc bù, không lặp).
- App: test trong [`background.rs`](../../../crates/app/src/background.rs) (lệnh tự mở, cửa sổ hiện sau cập nhật, báo một lần);
  `settings_can_change_but_not_the_first_launch_flag` trong [`mcp/tests.rs`](../../../crates/app/src/mcp/tests.rs).
- UI: [`reminderSettings.test.ts`](../../../ui/src/tests/reminderSettings.test.ts).
- App thật: [verify reminders.md](../../../.claude/skills/verify-self-manager/features/reminders.md).

## Ghi chú

- Android không dùng `tauri-plugin-notification` để hẹn: bản 2.8.1 không lưu thông báo hẹn từ Rust, nên không liệt kê lại được và mất
  khi khởi động lại máy. `Reminders.kt` tự giữ danh sách và tự hẹn bằng `AlarmManager`.
- Lệch spec gốc: `WebNOcode_ideas.md` để nhắc hạn chót ở mục "Later" và không có nhắc thời khoá biểu; đóng cửa sổ khi đồng hồ
  không chạy thì spec gốc thoát app, nay mặc định ẩn xuống khay.
