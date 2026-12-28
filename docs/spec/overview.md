---
summary: Self Manager là gì, chạy trên đâu, thuật ngữ chung và quy ước viết spec.
code: [crates/app/tauri.conf.json, crates/app/src/lib.rs, crates/core/src/service.rs]
related: [architecture.md, data-model.md, commands.md, deviations.md]
---
# Tổng quan

Self Manager là app quản lý bản thân, miễn phí, chạy offline, một người dùng, cho Windows và
Android. Tài liệu này mô tả đúng hành vi của **bản 0.3.0** theo code hiện tại.

## App làm gì

Gom vào một app những thứ một sinh viên cần để làm việc có kỷ luật:

- **Actually Output**: danh sách việc có đầu ra kiểm chứng được, xếp vào ma trận 4 ô, có hạn chót
  và thưởng/phạt tự đặt.
- **Pomodoro**: đồng hồ tập trung kèm danh sách việc nhỏ trong ngày.
- **Thời khoá biểu**: lịch tuần cố định, nhập từ file/PDF/ảnh (có thể nhờ AI đọc ảnh).
- **Lộ trình dài hạn**: việc dài hạn được tự xếp vào khoảng trống trong thời khoá biểu.
- **Mục tiêu**: cây mục tiêu năm / 3 tháng / tuần.
- **Nhật ký**: khoá bằng PIN, mã hoá trên đĩa.
- **Ghép máy bằng QR** và đồng bộ trực tiếp qua mạng LAN (cùng Wi-Fi), không qua server.
- **Sao lưu** ra file mã hoá, **xuất báo cáo lỗi**; trên Android có **tự cập nhật** từ GitHub Releases
  (Windows chưa có, cài bản mới bằng tay).
- **Nhắc nhở** trước sự kiện thời khoá biểu và trước hạn chót, trên cả Windows và Android.
- Trên Android có thêm **widget màn hình chính** và đồng bộ nền.

## Nền tảng và đặc điểm

| Mục | Giá trị |
|---|---|
| Nền tảng | Windows 10+ x64 (installer `.exe`), Android 7+ (`.apk`, `minSdk 24`; spec gốc ghi 10+) |
| Định danh | `app.selfmanager.desktop` (Windows), `app.selfmanager.android` (Android) |
| Stack | Tauri 2 · UI Svelte 5 + TypeScript · core Rust · SQLite · một ít Kotlin cho Android |
| Dữ liệu | Chỉ nằm trên máy người dùng (local-first). Không tài khoản, không cloud, không analytics |
| Mạng | Chỉ dùng cho: đồng bộ LAN giữa các máy đã ghép, kiểm tra/tải bản cập nhật, gọi AI khi người dùng bật |
| Ngôn ngữ UI | Tiếng Việt. Code, tên biến, commit: tiếng Anh |
| Người dùng | Một người trên mỗi bản cài. Mỗi bản cài độc lập |

## Thuật ngữ

| Trên UI | Nghĩa | Tên trong code |
|---|---|---|
| Việc (Actually Output) | Việc có đầu ra kiểm chứng được, nằm trong một ô | `task` |
| Cột nhập nhanh | Việc mới gõ, chưa xếp vào ô | quadrant `inbox` |
| Deadline / Quan trọng / Không quan trọng lắm / Nhờ người khác | Bốn ô của ma trận | `deadline` / `important` / `minor` / `delegated` |
| Hạn chót | Ngày giờ phải xong | `due_at` |
| Quá hạn | Quá hạn chót mà chưa xong | `overdue` (tính ra, không lưu) |
| Thưởng / Phạt | Phần thưởng / hình phạt tự đặt, dạng chữ tự do | `reward` / `penalty` |
| Đã chịu phạt | Người dùng xác nhận đã chịu phạt | penalty state `served` |
| Việc nhỏ | Một dòng trong danh sách Pomodoro hằng ngày | `small_task` |
| Phiên | Một pha tập trung đã hoàn thành (mặc định 25 phút) | `focus_session` |
| Liền mạch / Ngắt quãng | Hai chế độ chạy đồng hồ | `continuous` / `stepwise` |
| Thời khoá biểu (TKB) | Lịch tuần, lặp lại mỗi tuần | `timetable` |
| Sự kiện | Một khối trong TKB | `event` (`source`: `manual` / `import` / `roadmap`) |
| Đầu việc | Danh mục sự kiện, có tên và màu | `category` |
| Buổi (Sáng, Chiều, Tối, Khuya) | Phần trong ngày | `day_part`: `morning` / `afternoon` / `evening` / `night` |
| Việc dài hạn / Lộ trình | Việc được tự xếp mỗi tuần | `roadmap_item` |
| Mục tiêu năm / 3 tháng / tuần | Ba cấp mục tiêu | `goal.level`: `year` / `quarter` / `week` |
| Trang nhật ký | Một trang cho mỗi ngày | `diary_entry` |
| Mã khôi phục | Mã hiện một lần, mở nhật ký khi quên PIN | `recovery_code` |
| Máy đã ghép | Thiết bị đã ghép bằng QR | `paired_device` (`phone` / `computer`) |

## Bản đồ tài liệu spec

| File | Nội dung |
|---|---|
| [architecture.md](architecture.md) | Các lớp code, luồng gọi, mô hình lỗi, nền tảng |
| [data-model.md](data-model.md) | Bảng SQLite, cột chung, cái gì được sync/backup |
| [commands.md](commands.md) | Tra cứu Tauri command |
| [build-release-test.md](build-release-test.md) | Build, kiểm thử, phát hành |
| [deviations.md](deviations.md) | Chỗ code khác spec gốc `WebNOcode_ideas.md` |
| [features/](features/) | Mỗi tính năng một file, cùng một khung |

## Quy ước viết spec

**Code là sự thật.** Spec mô tả code đang chạy. Khi thấy spec và code lệch nhau: sửa spec cho đúng code,
hoặc sửa code rồi cập nhật spec trong cùng commit. Chỗ code khác `WebNOcode_ideas.md` ghi vào
[deviations.md](deviations.md). Các file `WebNOcode_*` trong `webNOcode_for_SM/` là spec gốc cố định, không sửa.

**Khung file tính năng.** Mỗi file trong `features/` có front-matter (khối metadata đầu file) gồm
`summary`, `code`, `tables`, `related`, rồi đúng các mục H2 theo thứ tự:
`Mục đích`, `Hành vi`, `Quy tắc`, `Trạng thái & lỗi`, `Dữ liệu`, `Commands`, `Giao diện`,
`Kiểm thử`, `Ghi chú`. Mục nào không có nội dung thì ghi "Không có."

**Mã quy tắc.** Mỗi quy tắc nghiệp vụ có mã `BR-<TIỀN TỐ>-<số>`, tiền tố theo file:

| Tiền tố | File | Tiền tố | File |
|---|---|---|---|
| `AO` | actually-output.md | `DIA` | diary.md |
| `PEN` | penalties.md | `SYN` | sync-pairing.md |
| `POM` | pomodoro.md | `BAK` | backup.md |
| `TKB` | timetable.md | `SET` | settings.md |
| `AI` | ai-reading.md | `MOB` | mobile-android.md |
| `RM` | roadmap.md | `UPD` | update-errlog.md |
| `GOAL` | goals.md | `MCP` | mcp.md |
| `THEME` | theme.md | `REM` | reminders.md |
| `COPY` | data-copies.md | `NOTE` | notes.md |

Nếu quy tắc tương ứng một mục trong spec gốc thì ghi kèm, ví dụ `BR-AO-01 (gốc BR-01)`.
Mã đã phát hành thì không đánh lại số; quy tắc bị bỏ thì đánh dấu "đã bỏ" thay vì xoá.

**Link tới code.** Dùng đường dẫn tương đối tính từ file đang viết, kèm tên hàm/kiểu
(ví dụ `` [`push_overdue`](../../../crates/core/src/tasks/mod.rs) ``). Không ghi số dòng vì dễ lỗi thời.

**Độ dài.** Mỗi file dưới khoảng 300 dòng. Dài hơn thì tách file con và link từ file chính.

**Thuật ngữ UI.** Trích chữ trên UI đúng nguyên văn tiếng Việt, có dấu, trong ngoặc kép.
