---
summary: Giao diện điện thoại (5 tab dưới, bottom sheet, vuốt/kéo) và phần riêng Android — widget màn hình chính, đồng bộ nền, quét QR hệ thống, thông báo, khác biệt so với desktop.
code: [ui/src/Root.svelte, ui/src/lib/shell.ts, ui/src/mobile/MobileApp.svelte, ui/src/mobile/TodayScreen.svelte, ui/src/mobile/CalendarScreen.svelte, ui/src/mobile/MoreScreen.svelte, ui/src/mobile/BottomSheet.svelte, ui/src/mobile/route.ts, ui/src/mobile/moveTask.ts, ui/src/mobile/mobile.css, crates/app/src/phone.rs, crates/app/src/lib.rs, crates/app/gen/android/app/src/main/java/app/selfmanager/android/MainActivity.kt, crates/app/gen/android/app/src/main/java/app/selfmanager/android/PhonePlugin.kt, crates/app/gen/android/app/src/main/java/app/selfmanager/android/MatrixWidget.kt, crates/app/gen/android/app/src/main/java/app/selfmanager/android/SyncService.kt, crates/app/gen/android/app/src/main/java/app/selfmanager/android/Reminders.kt, crates/app/capabilities/mobile.json, crates/app/gen/android/app/src/main/AndroidManifest.xml]
tables: [app_meta]
related: [actually-output.md, pomodoro.md, reminders.md, timetable.md, goals.md, roadmap.md, diary.md, settings.md, sync-pairing.md, update-errlog.md, ../architecture.md]
---
# Điện thoại & Android

## Mục đích

Cùng một app chạy trên Android với bố cục cho ngón tay: mọi tính năng của desktop vẫn có, nhưng việc hay
làm nhất (Actually Output, Pomodoro, Lịch) nằm ở tab dưới. Thêm phần chỉ Android mới có: widget màn hình
chính, giữ đồng bộ khi tắt màn hình, tự cập nhật. File này chỉ mô tả phần riêng của điện thoại; luật
nghiệp vụ của từng tính năng nằm ở file tính năng đó.

## Hành vi

### Chọn bố cục

1. [`Root.svelte`](../../../ui/src/Root.svelte) hỏi `app.state` để lấy `platform`. Bản release trên
   Android có thể gọi trước khi core sẵn sàng nên thử lại tối đa 20 lần, mỗi lần cách 100 ms.
2. [`chooseShell`](../../../ui/src/lib/shell.ts): `platform === 'android'` → `MobileApp`; ngược lại
   `App` (desktop). Hỏi mãi không được → desktop (desktop tự báo lỗi).
3. Chỉ khi chạy từ Vite dev server (`import.meta.env.DEV`), `localStorage['sm-mobile'] === '1'` ép
   bố cục điện thoại trên Windows để thử. Bản đóng gói bỏ qua khoá này.

### Khung điện thoại

- [`MobileApp.svelte`](../../../ui/src/mobile/MobileApp.svelte) (`[data-id=khung-dien-thoai]`):
  - Header: logo, "<Thứ>, dd/mm", dòng nhỏ "Tuần N · <trạng thái đồng bộ>" (`đã đồng bộ`, `đang đồng
    bộ`, `mất kết nối`, `chưa ghép máy`), chip `[data-id=chip-dem-pomo]` "⏱ n/4 phiên" mở tab
    Pomodoro.
  - Tab dưới `[data-id=thanh-tab]`: `tab-hom-nay` "Actually Output", `tab-pomodoro` "Pomodoro",
    `tab-lich` "Lịch", `tab-ghi-chu` "Ghi chú" ([notes.md](notes.md)), `tab-them` "Thêm". Tab là nút có `aria-current=page`, không phải `role=tab`.
  - Đổi tab cuộn về đầu. Rời Nhật ký → lưu chữ dở và khoá (như desktop); có trang cũ đang sửa thì hỏi
    "Bỏ thay đổi?" trước.
  - Lần đầu mở: bottom sheet `[data-id=sheet-chao-mung]` "Chào bạn đến với Self Manager", ô tên
    `o-ten-chao`, "Bỏ qua" / "Bắt đầu" (xem [settings.md](settings.md)).
  - Toast nổi ở đáy, trên thanh tab.
- Toàn màn hình tràn viền: `MainActivity` gọi `enableEdgeToEdge()`, UI thêm `viewport-fit=cover` và
  đệm `env(safe-area-inset-*)`. Giờ, pin và thanh điều hướng đổi trắng/đen theo màu nền của giao diện điện thoại
  ([`watch_look`](../../../crates/app/src/phone.rs) → `PhonePlugin.systemBars`), không theo chế độ tối của máy.

### Tab Actually Output ([`TodayScreen.svelte`](../../../ui/src/mobile/TodayScreen.svelte))

Một ô hiện mỗi lần thay cho ma trận 4 ô. Luật xếp, hạn chót, thưởng/phạt: [actually-output.md](actually-output.md),
[penalties.md](penalties.md).

1. Thẻ "Đang chịu phạt: <phạt cũ nhất>" (+"(+N hình phạt khác)") → sheet hình phạt ("Để sau" /
   "Đã chịu phạt"). Hình phạt mới phát sinh tự mở sheet một lần mỗi phiên app.
2. Hàng chọn ô `tab-o-deadline`, `tab-o-quan-trong`, `tab-o-khong-qt`, `tab-o-nho` (nhãn ngắn
   "Deadline", "Quan trọng", "Không QT", "Nhờ người") kèm số việc. Vuốt ngang trên vùng ô
   `[data-id=khu-ma-tran]` sang ô kế/trước.
3. Mỗi việc: ô tick xong (`nut-xong-<id>`), chạm tên mở sheet chi tiết (`mo-viec-<id>`), "⋯" mở sheet
   chuyển ô (`nut-chuyen-<id>`). Hiện "Quá hạn", ⚡, 🎁, "⏰ hạn", thời gian còn lại (ô Deadline), "👤
   người nhận", "↪ tự đẩy từ …". Ô trống: "Ô này trống. Thêm việc ở Nhập nhanh nhé.".
4. "Nhập nhanh": ô `o-nhap-nhanh` + "＋" → toast "Đã thêm vào chờ xếp", việc thành chip trong
   `ds-cho-xep`. Chạm chip → sheet "Xếp vào ô nào?"; kéo chip thả lên tab ô hoặc vùng ô đang mở
   (cách kéo: [actually-output.md](actually-output.md)).
5. Thả/chọn "Deadline" hoặc "Nhờ người" → chuyển ngay. "Quan trọng"/"Không quan trọng lắm" → mở sheet
   `[data-id=sheet-chuyen-o]` với ô đó đã chọn, giờ mặc định `21:00`, khi việc kéo chưa có hạn hoặc hạn còn ≤ 3 ngày.
6. "✓ Đã xong N" mở danh sách việc xong, "↩ Hoàn" trả về ô cũ, "Xem thêm".

### Tab Pomodoro, Lịch, Thêm

- Pomodoro: nhúng nguyên `PomodoroPage` của desktop ([pomodoro.md](pomodoro.md)).
- Lịch ([`CalendarScreen.svelte`](../../../ui/src/mobile/CalendarScreen.svelte)): "Thời khóa biểu" /
  "Lịch lặp lại mỗi tuần."; hai chế độ "Xem lịch" (dải 7 ngày, sự kiện chia theo Sáng/Chiều/Tối
  theo giờ bắt đầu) và "Rà soát & sửa" (danh sách, "＋ Thêm sự kiện", sheet sửa). Chưa có TKB → "Chưa có thời khóa
  biểu đang dùng." + `[data-id=nut-nhap-tkb]` mở trang quản lý TKB của desktop. Luật:
  [timetable.md](timetable.md).
- Thêm ([`MoreScreen.svelte`](../../../ui/src/mobile/MoreScreen.svelte)): 4 ô `di-muc-tieu`,
  `di-lo-trinh`, `di-nhat-ky`, `di-cai-dat`, mỗi ô có dòng tóm tắt sống ("N mục tiêu năm · M mục tiêu
  tuần", "N việc · M buổi đã xếp tuần này", trạng thái nhật ký). Mở trang desktop tương ứng trong khung,
  có nút "← Thêm".
- Nhật ký trên điện thoại mở khoá ngay khi bấm số thứ 6 ([diary.md](diary.md)).

### Widget màn hình chính

1. Core dựng `WidgetSnapshot` ([`snapshot`](../../../crates/app/src/phone.rs)) lúc khởi động và sau mỗi
   `data_changed`, `day_changed`, `timer_phase_ended` (gom trong 500 ms), gửi sang Kotlin
   `PhonePlugin.showWidget`.
2. Kotlin lưu JSON vào SharedPreferences `matrix_widget/snapshot` rồi vẽ lại mọi widget. Widget không tự
   cập nhật theo chu kỳ (`updatePeriodMillis = 0`); app chưa mở lần nào → "Mở app để cập nhật".
3. **"Actually Output · 4 ô"** (`MatrixWidgetLarge`, 4×2 ô lưới, tối thiểu 250×110 dp): ngày "<Thứ>,
   dd/mm", 4 ô Deadline / Quan trọng / Không quan trọng lắm / Nhờ người, mỗi ô có số việc chưa xong, tối
   đa 3 tên việc, dòng "+N việc" nếu còn; ô rỗng ghi "Không có việc". Chân: "⏱ n/4 phiên", "Đồng bộ
   HH:MM" hoặc "Chưa đồng bộ".
4. **"Actually Output · từng ô"** (`MatrixWidgetSmall`, 2×2): một ô mỗi lần, nhãn "<tên ô> · N", 3 tên
   + "+N việc", 4 chấm chỉ ô đang xem, nút ‹ › đổi ô (nhớ riêng cho từng widget, khoá `board_<id>`).
   Chân rút gọn "⏱ n/4", "↻ HH:MM".
5. Chạm vùng việc mở app (`MainActivity`). Widget chỉ để xem, không sửa được việc.
6. Hai widget ghi chú (`NoteListWidget`, `NoteWidget`): xem [notes.md](notes.md#đưa-ghi-chú-ra-màn-hình-chính).

### Đồng bộ nền

1. Cài đặt → "Đồng bộ nền" (`[data-id=cd-dong-bo-nen]`, chỉ hiện khi `available`) → công tắc
   `cd-cong-tac-dong-bo-nen` "Đồng bộ cả khi tắt màn hình" (mặc định tắt): "Giữ kết nối với máy đã ghép
   khi tắt màn hình, kèm một thông báo cố định “Self Manager đang đồng bộ”. Tốn pin hơn một chút."
2. Bật → ghi `app_meta.background_sync = on` → `PhonePlugin.backgroundSync {on: true}` khởi động
   `SyncService` (foreground service loại `specialUse`) với thông báo kênh "Đồng bộ nền": "Self Manager
   đang đồng bộ" / "Giữ kết nối với máy đã ghép cả khi tắt màn hình". Service giữ `PARTIAL_WAKE_LOCK` và
   Wi-Fi lock `SelfManager:sync`, `MulticastLock` `SelfManager:nearby-background`; nó không tự làm gì, chỉ giữ tiến trình Rust sống.
3. Tắt → `off`, dừng service, nhả các lock. Bật sẵn thì mỗi lần app khởi động service chạy lại.
   Service `START_NOT_STICKY`: hệ thống giết app thì không tự bật lại.
4. Lỗi khi bật/tắt → toast, công tắc trở về trạng thái core trả.

### Nhắc nhở

Các mốc nhắc của 14 ngày tới được giao cho hệ thống qua `PhonePlugin.scheduleReminders`, nên vẫn nhắc khi app đã đóng và sau
khi khởi động lại máy. Kênh thông báo "Nhắc nhở". Luật và giới hạn: [reminders.md](reminders.md).

### Khởi động trên Android

Theo thứ tự trong [`run`](../../../crates/app/src/lib.rs): đăng ký plugin `barcode-scanner`,
`opener`, `fs`, `self-update`, `phone` → hỏi quyền thông báo (Android 13+, chỉ khi chưa trả lời) →
hỏi quyền mạng nội bộ (Android 17+, chỉ khi đã ghép máy, xem [sync-pairing.md](sync-pairing.md)) →
bật lại đồng bộ nền nếu đang `on` → kiểm tra tự cập nhật ([update-errlog.md](update-errlog.md)) →
bắt đầu theo dõi widget và nhắc nhở → bật sync engine nếu đã ghép.

## Quy tắc

- **BR-MOB-01** Android luôn dùng bố cục điện thoại; Windows luôn dùng desktop, trừ ghi đè `sm-mobile`
  ở chế độ dev.
- **BR-MOB-02** Vuốt đổi ô cần |dx| ≥ 50 px và |dx| ≥ 1,5 × |dy|; vuốt trái sang ô kế. Kéo việc trong ô
  bắt đầu sau khi giữ yên 0,4 giây; kéo chip chờ xếp bắt đầu ngay khi ngón tay đi 8 px. Cú click ngay sau vuốt/kéo (trong 400 ms) bị nuốt để không mở nhầm việc.
- **BR-MOB-08** Vuốt ngang ngoài khung ma trận đổi tab theo thứ tự thanh dưới (cùng ngưỡng BR-MOB-02), màn chạy theo ngón
  tay; hai đầu đứng yên. Trong trang con của Thêm, vuốt sang phải về Thêm. Bắt đầu vuốt từ ô nhập, sheet, bảng cuộn ngang
  hoặc phần tử `data-own-swipe` thì không đổi tab.
- **BR-MOB-03 (gốc BR-02)** Sheet chuyển ô kiểm trước như core: "Quan trọng"/"Không quan trọng lắm" cần
  hạn chót ở tương lai ("Ô này bắt buộc có hạn chót", "Hạn chót phải ở tương lai", "Ngày hoặc giờ không
  hợp lệ"); tên rỗng → "Hãy nhập tên việc". Core đẩy vào Deadline nếu còn ≤ 3 ngày → toast "Còn dưới 3
  ngày nên việc vào thẳng ô Deadline"; ngược lại "Đã xếp vào ô <tên ô>".
- **BR-MOB-04** Widget chỉ tính việc chưa xong ở 4 ô (không tính cột nhập nhanh), theo thứ tự danh sách
  của core; "đồng bộ lúc" = `last_synced_at` mới nhất trong các máy đã ghép; phiên = phiên hôm nay.
- **BR-MOB-05** Nhật ký tự khoá khi app ở trạng thái `Suspended` liên tục 60 giây (cờ `IN_FRONT` theo
  `WindowEvent::Suspended/Resumed`); UI lưu chữ dở sau 55 giây `blur` hoặc trang bị ẩn.
- **BR-MOB-06** Đồng bộ nền chỉ chạy khi người dùng bật; mặc định tắt.
- **BR-MOB-07** Chuông Pomodoro trên Android là thông báo được hẹn trước với hệ thống
  (`allow_while_idle`), tiêu đề "⏱ Hết giờ Pomodoro", nội dung "Mở Self Manager để sang vòng tiếp
  theo.", mỗi mốc kết thúc một id riêng nên hẹn lại không bị nhân đôi ([pomodoro.md](pomodoro.md)).

## Trạng thái & lỗi

| Tình huống | Hiển thị |
|---|---|
| Core chưa sẵn sàng khi mở app | Thử lại 20 × 100 ms rồi mới rơi về desktop |
| Không quét được QR | "Chưa quét được mã. Hãy bấm Quét lại, hoặc chọn ảnh chụp mã QR." |
| Mở Cài đặt hệ thống từ app | `UNSUPPORTED` `unsupported_system_settings` "Điện thoại chưa hỗ trợ mở cài đặt '<kind>'" |
| Widget chưa có dữ liệu | "Mở app để cập nhật" |
| Bật đồng bộ nền lỗi | Toast thông báo lỗi; công tắc giữ trạng thái cũ |

## Dữ liệu

| Nơi | Khoá | Ý nghĩa |
|---|---|---|
| `app_meta` | `background_sync` | `on` / `off` |
| SharedPreferences `matrix_widget` | `snapshot` | JSON `{date, sessions_today, sync_at_ms, boards[4]: {key, count, titles}}` |
| SharedPreferences `matrix_widget` | `board_<widgetId>` | Ô đang xem của widget nhỏ (0–3) |
| SharedPreferences `note_widgets` | `list`, `note_<widgetId>` | Danh sách ghi chú; nội dung ghi chú của từng widget (`gone: true` khi đã xoá), kèm `look` là các màu của nó |
| Kho khoá | – | Android Keystore qua `android_native_keyring_store` ([diary.md](diary.md)) |

## Commands

| Command | Ghi chú |
|---|---|
| `backgroundSync.status` | `{available, enabled}`; Windows trả `available: false` |
| `backgroundSync.set {enabled}` | Android: ghi meta + bật/tắt service |
| `app.state` | `platform` (`windows`/`android`) quyết định bố cục |

Lệnh plugin native (không gọi từ UI): `phone|showWidget`, `phone|systemBars`, `phone|backgroundSync`, `phone|scheduleReminders`,
`phone|localNetwork`, `phone|showNotes`, `phone|pinnedNotes`, `phone|pinNote`, `phone|noteTarget`, `phone|showKeyboard`; plugin
`self-update` xem [update-errlog.md](update-errlog.md).

## Giao diện

| Khác biệt | Desktop | Điện thoại |
|---|---|---|
| Điều hướng | Thanh bên `thanh-ben` | Header + 5 tab dưới |
| Hộp thoại | Dialog giữa màn | Bottom sheet ([`BottomSheet.svelte`](../../../ui/src/mobile/BottomSheet.svelte)): chạm nền mờ hoặc Escape để đóng |
| Ma trận việc | 4 ô + cột nhập nhanh, kéo thả chuột | 1 ô mỗi lần, vuốt, giữ rồi kéo |
| Mở khoá nhật ký | Bấm "Mở khóa" | Tự mở ở số thứ 6 |
| Quét QR | Webcam + `jsQR` | Trình quét hệ thống |
| Đọc ảnh bằng AI trên máy | Có (tác tử cục bộ) | Không (`NoAgents`) |
| Khay hệ thống, ẩn khi đóng, tự mở cùng máy | Có | Không |
| Nhắc nhở | App phải đang chạy (ở khay) | Hệ thống nhắc cả khi app đóng |
| Widget, đồng bộ nền, tự cập nhật | Không | Có |

Quyền Android (`AndroidManifest.xml`): `INTERNET`, `ACCESS_NETWORK_STATE`, `USE_EXACT_ALARM`
(`SCHEDULE_EXACT_ALARM` tới API 32), `REQUEST_INSTALL_PACKAGES`, `UPDATE_PACKAGES_WITHOUT_USER_ACTION`,
`FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_SPECIAL_USE`, `WAKE_LOCK`, `VIBRATE`, `RECEIVE_BOOT_COMPLETED`. `allowBackup=false`. Quyền camera
xin lúc chạy qua plugin `barcode-scanner` (capability [`mobile.json`](../../../crates/app/capabilities/mobile.json):
`barcode-scanner:default`).

## Kiểm thử

- UI: [`ui/src/tests/mobile.test.ts`](../../../ui/src/tests/mobile.test.ts) — "Shell selection",
  "Phone navigation", "Move sheet", "Swipe and drag on Actually Output", "Self-update switch",
  "Background sync switch", "Diary on the phone", "QR pairing on the phone".
- Rust: test `shows_open_tasks_of_each_board_with_the_latest_sync` trong
  [`phone.rs`](../../../crates/app/src/phone.rs).
- App thật / emulator: [verify phone-shell.md](../../../.claude/skills/verify-self-manager/features/phone-shell.md)
  (vỏ điện thoại, widget, đồng bộ nền, ghép emulator với desktop).

## Ghi chú

- Widget lớn ghi "Nhờ người" thay vì "Nhờ người khác"; màu chữ "Quan trọng" trên widget là `#B86F00`
  (đậm hơn `--cam` trong app) để đọc được trên nền sáng.
- Lệch spec gốc:
  - Spec gốc không có widget, đồng bộ nền, tự cập nhật — đều là phần thêm của 0.2–0.3.
  - UC-18 nói Android đồng bộ khi foreground hoặc đang chạy timer; code thêm foreground service tuỳ chọn.
  - BR-17 yêu cầu chặn chụp màn hình ở màn nhật ký trên Android: chưa làm.
  - Spec gốc mô tả điện thoại có ma trận 4 ô với "nút chuyển" (UC-01); code dùng 1 ô mỗi lần + vuốt/kéo.
