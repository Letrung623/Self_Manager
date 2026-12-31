---
summary: Chỗ code 0.3.0 khác spec gốc WebNOcode_*.md, và các lỗi/giới hạn đã biết tìm thấy khi viết spec.
code: []
related: [overview.md, architecture.md, data-model.md, features/]
---
# Lệch spec gốc và lỗi đã biết

File này gom hai loại thông tin để người sửa code thấy ngay:

1. **Lệch spec gốc**: code khác `webNOcode_for_SM/WebNOcode_ideas.md` / `webNOcode_for_SM/WebNOcode_DesignSystem.md`, thường là chủ ý
   (thêm tính năng, đổi cách làm). Spec trong `docs/spec/` mô tả theo code.
2. **Lỗi & giới hạn đã biết**: hành vi có vẻ sai hoặc thiếu, phát hiện lúc đọc code để viết spec
   (2026-12-22). Chưa sửa. Mục nào ghi "cần kiểm chứng" là mới thấy qua code, chưa chạy thử.

Chi tiết từng mục nằm ở mục "Ghi chú" của file tính năng được link. Sửa xong một lỗi thì xoá dòng ở
đây và cập nhật file tính năng trong cùng commit.

## 1. Lệch spec gốc

### Phạm vi: phần thêm so với spec gốc

| Thêm | File |
|---|---|
| Đọc ảnh/PDF scan bằng AI (API key riêng hoặc AI cài trên máy), thay cho OCR Tesseract trên máy | [ai-reading.md](features/ai-reading.md), [timetable-import.md](features/timetable-import.md) |
| Tự cập nhật từ GitHub Releases (Android, Windows) | [update-errlog.md](features/update-errlog.md) |
| Bản sao dữ liệu tự động, hỏi khôi phục khi app trống (Windows) | [data-copies.md](features/data-copies.md) |
| Ghi lỗi trên máy và xuất báo cáo lỗi | [update-errlog.md](features/update-errlog.md) |
| Nhắc nhở trước sự kiện thời khoá biểu và hạn chót; app Windows chạy ngầm và tự mở cùng máy. Spec gốc để nhắc hạn chót ở "Later" | [reminders.md](features/reminders.md) |
| Widget màn hình chính Android | [mobile-android.md](features/mobile-android.md) |
| Công tắc đồng bộ nền Android (foreground service); spec gốc: chỉ khi app ở foreground | [sync-pairing.md](features/sync-pairing.md) |
| Từ chối đồng bộ khi đồng hồ hai máy lệch > 1 giờ (`clock_skew`) | [sync-pairing.md](features/sync-pairing.md) |
| Trang Ghi chú (Markdown, đồng bộ, sao lưu), widget ghi chú Android, cửa sổ ghi chú nổi và thư mục file `.md` hai chiều trên Windows | [notes.md](features/notes.md) |
| Nút "Đồng bộ ngay", nhật ký đồng bộ, sự cố `permission_needed` / `not_paired` / `bad_data` | [sync-pairing.md](features/sync-pairing.md) |
| Trạng thái nhật ký `needs_unify` + `diary.unify` (hai máy tự tạo nhật ký sau khi đã ghép) | [diary.md](features/diary.md) |
| Khoá `first_launch_done` (được đồng bộ) | [settings.md](features/settings.md) |
| Lỗi sự kiện `incomplete`, cho phép trường NULL để chứa hàng AI đọc thiếu | [timetable.md](features/timetable.md) |
| Sửa mục tiêu được đổi cha; core tính tiến độ cả mục tiêu năm (UI không hiện) | [goals.md](features/goals.md) |
| App AI trên máy (Claude Desktop, Claude Code, Cursor, Gemini CLI, Antigravity) dùng dữ liệu qua MCP, chỉ Windows; bảng `ai_undo` | [mcp.md](features/mcp.md) |
| Giao diện của riêng bạn (AI, mẫu, chỉnh tay); spec gốc chỉ có một giao diện sáng | [theme.md](features/theme.md) |

### Nền tảng, kiến trúc, dữ liệu

- Android tối thiểu là **7.0** (`minSdk 24`), spec gốc ghi 10+. Bản release chỉ build `arm64`.
- Module core là một `mod.rs` mỗi tính năng, không chia service/repo. Kotlin nằm trong
  `crates/app/gen/android`, không có `plugins/platform-android/`. mDNS làm bằng Rust (`mdns-sd`).
- Trait Platform không có `Ocr`; có thêm `Web`, `Agents`, `Pdf`, `EventSink`.
- "Một hàng ghi" là `Mutex` quanh transaction. Scheduler chạy mỗi 60 s và khi pha đồng hồ hết; không có
  mốc riêng 00:00, không đợi sync 10 s lúc mở app.
- Kiểu TypeScript trong `ui/src/lib/types.ts` viết tay, không dùng `crates/core/bindings/` do `ts-rs` sinh.
- Lỗi giải mã input của command gọi thẳng là chuỗi của Tauri, không phải `AppError`.
- Dữ liệu khác tên/cột so với spec gốc (`updated_by`, `penalty_event`, `small_task`, `timer_state`,
  `paired_device`), thêm bảng `ai_key`, `ai_attempt`, thêm khoá `app_meta` và khoá trong kho khoá OS.
  Xem [data-model.md](data-model.md).
- Kho khoá Windows là Credential Manager (crate `keyring`), không phải DPAPI.
- Khoá AI **được đồng bộ** (bản niêm phong) nhưng không sao lưu; spec gốc nói không bao giờ đồng bộ.

### Hành vi

| Tính năng | Khác spec gốc | File |
|---|---|---|
| Thời khoá biểu | Sự kiện đặt vào giờ bất kỳ, không cần nằm trong một buổi; lưới tuần liền mạch, bỏ chú giải buổi; `timetable.week` không còn `day_parts` | [timetable.md](features/timetable.md) |
| Actually Output | Điện thoại cho từ chối việc bị đẩy sang Deadline khi còn ≤ 3 ngày: nút "Hủy" trong 5 giây, việc ở lại ô đã chọn tới hạn (gốc: BR-01 luôn đẩy) | [actually-output.md](features/actually-output.md) |
| Phạt | Popup hiện từng phạt một kèm "Còn N hình phạt nữa", chỉ khi trang Actually Output mở | [penalties.md](features/penalties.md) |
| Phạt | Huỷ phạt chạy sau mọi lần gộp dữ liệu, kể cả khôi phục sao lưu | [penalties.md](features/penalties.md) |
| Pomodoro | Chuẩn bị là đồng hồ riêng, người dùng tự chọn; Chạy luôn bắt đầu bằng pha làm (gốc: mỗi lượt mở đầu bằng 10 phút chuẩn bị) | [pomodoro.md](features/pomodoro.md) |
| Pomodoro | Đóng ngày trễ tối đa ~1 phút sau 00:00; Android chỉ có thông báo hẹn trước, không chuông trong app | [pomodoro.md](features/pomodoro.md) |
| Vỏ Windows | Đóng cửa sổ thì ẩn xuống khay cả khi đồng hồ không chạy (gốc: thoát app); tắt được trong Cài đặt | [reminders.md](features/reminders.md) |
| Cài đặt | Thời lượng Pomodoro nằm ở trang Pomodoro; mục "Thời gian làm việc & Tên" | [settings.md](features/settings.md) |
| Thời khoá biểu | Điện thoại xem từng ngày (không lưới 7 cột), không có ô nhập file | [timetable.md](features/timetable.md) |
| Nhật ký | Ghép máy khi cả hai có nhật ký: hỏi PIN **cả hai** máy; hai bản cùng ngày được ghép khi mở trang | [diary.md](features/diary.md) |
| Đồng bộ | QR mang tối đa 4 địa chỉ | [sync-pairing.md](features/sync-pairing.md) |
| Điện thoại | Ma trận xem 1 ô mỗi lần + vuốt/kéo, thay cho 4 ô với nút chuyển | [mobile-android.md](features/mobile-android.md) |
| Sao lưu | Loại `ai_key` khỏi file; file không mở được phần nhật ký thì bỏ phần đó thay vì từ chối cả file | [backup.md](features/backup.md) |

## 2. Lỗi & giới hạn đã biết

### Ảnh hưởng người dùng

| # | Vấn đề | File |
|---|---|---|
| K-01 | **AI đọc ảnh trên Android có thể hỏng**: hộp chọn file trả `content://`, code đọc bằng `tokio::fs`. Cần kiểm chứng trên máy | [ai-reading.md](features/ai-reading.md) |
| K-02 | Hạn chót có ngày mà trống giờ: desktop lấy 23:59, điện thoại lấy 21:00 | [actually-output.md](features/actually-output.md) |
| K-03 | Sheet chuyển ô trên điện thoại cho đưa việc đã quá hạn vào Deadline / Nhờ người khác, quá hạn ngay | [actually-output.md](features/actually-output.md) |
| K-04 | Phạt riêng của việc nhỏ hiện lý do "“<tên>” quá hạn"; câu "Phạt chỉ kích hoạt 1 lần cho việc này…" hiện cả với phạt Pomodoro | [penalties.md](features/penalties.md) |
| K-05 | Phạt Pomodoro tạo lúc nửa đêm chỉ hiện khi người dùng mở trang Actually Output | [penalties.md](features/penalties.md) |
| K-06 | Mục tiêu dài 201–300 ký tự bấm "→ Actually Output" bị lỗi (tên việc tối đa 200) | [goals.md](features/goals.md) |
| K-07 | "Xếp lại" ở Lộ trình báo `no_active_timetable` khi chưa có TKB đang dùng (lưu thì tự tạo TKB) | [roadmap.md](features/roadmap.md) |
| K-08 | Đổi ưu tiên/thời lượng việc dài hạn chỉ xếp lại TKB đang dùng; chỉ đổi tên việc thiếu buổi vẫn hiện "Lịch của bạn đã full" | [roadmap.md](features/roadmap.md) |
| K-10 | "Mở lại" trong "Các lịch đã tạo" thất bại im lặng nếu lịch còn lỗi | [timetable.md](features/timetable.md) |
| K-11 | Nhập TKB bằng AI không đổi tiết → giờ như nhập file | [timetable-import.md](features/timetable-import.md) |
| K-13 | Hộp chào mừng hiện một lần cho cả nhóm máy đã ghép (vì `first_launch_done` được đồng bộ) | [settings.md](features/settings.md) |
| K-14 | Pomodoro: không có nút dừng hẳn; chưa xử lý bị từ chối quyền thông báo (`alarm_ready` luôn `true`); đổi chế độ khi đang chạy không hẹn lại thông báo Android | [pomodoro.md](features/pomodoro.md) |
| K-15 | Android chưa chặn chụp màn hình ở màn nhật ký (`FLAG_SECURE`) | [diary.md](features/diary.md) |
| K-16 | Nút Back của Android không đóng hộp thoại / bottom sheet | [mobile-android.md](features/mobile-android.md) |
| K-17 | Sau merge, `repair()` không đánh dấu sự kiện chồng giờ `needs_review` | [sync-pairing.md](features/sync-pairing.md) |
| K-19 | Widget ghi "Nhờ người" thay vì "Nhờ người khác"; màu chữ "Quan trọng" khác app | [mobile-android.md](features/mobile-android.md) |
| K-21 | MCP: kết nối Claude Desktop, Cursor, Gemini CLI và Antigravity mới kiểm bằng unit test và thư mục giả của bản debug, chưa mở các app đó để thấy chúng gọi tool; đường dẫn bản Microsoft Store của Claude Desktop suy ra từ file trên máy dev; hoàn lại TKB không chạy trong một giao dịch, buổi dựng lại có id mới, buổi chưa đủ thông tin bị bỏ qua; tắt app cưỡng bức để lại `mcp-endpoint.json` cũ (vô hại) | [mcp.md](features/mcp.md) |
| K-22 | Giao diện riêng: chọn ảnh, nhập và xuất file trên Android mới thử trên máy ảo, chưa thử trên máy thật | [theme.md](features/theme.md) |
| K-23 | Android: đồng hồ Pomodoro đang chạy mà khởi động lại máy thì mất chuông hết pha, vì `tauri-plugin-notification` không lưu thông báo hẹn từ Rust. Đọc từ code plugin, chưa chạy thử | [pomodoro.md](features/pomodoro.md) |
| K-24 | AI app nhờ mở hộp thoại lúc một hộp thoại khác hay hộp chào mừng đang mở: app bỏ qua nhưng vẫn trả `opened: true` | [mcp.md](features/mcp.md) |
| K-25 | Tắt tự cập nhật lúc bản mới đã tải xong mà Pomodoro đang chạy: thông báo vẫn hiện một lần khi đồng hồ dừng | [update-errlog.md](features/update-errlog.md) |

### Kỹ thuật & giao diện

- Lỗi Rust không đi qua command (vòng đồng bộ, tự cập nhật, scheduler) không được ghi log, trừ panic.
- Số phiên bản chỉ đúng ở `crates/app/tauri.conf.json`; `Cargo.toml` và `ui/package.json` vẫn 0.1.0.
- Không có CI (`.github/` không tồn tại). Chưa có test tự động cho Undo việc nhỏ và chuông Android.
- Giao diện: còn màu hardcode trên màn điện thoại, nhiều nút icon thiếu `aria-label`, desktop chưa có
  `:focus-visible` chung, hộp thoại không giữ focus, chưa có style `disabled`. Xem
  [design/colors.md](../design/colors.md) và [design/accessibility.md](../design/accessibility.md).
- `data-id` thẻ việc không đồng nhất: desktop dùng id thô, điện thoại dùng `viec-{id}`.
- File verify `diary.md` từng ghi thấy màn khoá sau khi đặt PIN: nguyên nhân là lỗi nhận sai cửa sổ ở trước (kiểm chứng 2026-12-22, đã sửa 2026-12-24).
