# Tài liệu Self Manager

Bản đồ tài liệu cho lập trình viên và AI agent. Hướng dẫn cho người dùng cuối nằm ở
[README.md](../README.md) gốc repo.

Mọi file mô tả **code bản 0.3.0**. Code là sự thật: thấy tài liệu lệch code thì sửa tài liệu
(hoặc sửa code và tài liệu trong cùng commit).

## Đọc theo thứ tự nào

**AI agent, trước khi sửa một tính năng:**

1. File này, để tìm đúng file.
2. Vài dòng front-matter đầu file tính năng (`summary`, `code`, `tables`, `related`) để biết file có liên quan không.
3. File tính năng đó, đặc biệt mục `Quy tắc` và `Ghi chú`.
4. Chỉ khi cần: [architecture.md](spec/architecture.md), [data-model.md](spec/data-model.md), [commands.md](spec/commands.md).
5. Làm UI: [design/new-feature-checklist.md](design/new-feature-checklist.md) và các file design nó trỏ tới.

**Người mới vào dự án:** [overview.md](spec/overview.md) → [architecture.md](spec/architecture.md) →
[design/principles.md](design/principles.md) → file tính năng bạn quan tâm.

## Tìm nhanh

| Câu hỏi | Mở file |
|---|---|
| App làm gì, thuật ngữ, quy ước viết spec | [spec/overview.md](spec/overview.md) |
| Code chia lớp ra sao, luồng gọi, lỗi, vòng đời app | [spec/architecture.md](spec/architecture.md) |
| Bảng SQLite, cái gì đồng bộ / sao lưu / chỉ ở máy | [spec/data-model.md](spec/data-model.md) |
| Một Tauri command làm gì, sự kiện gửi lên UI | [spec/commands.md](spec/commands.md) |
| Chạy dev, test, verify, phát hành | [spec/build-release-test.md](spec/build-release-test.md) |
| Code khác spec gốc chỗ nào, lỗi đã biết | [spec/deviations.md](spec/deviations.md) |
| Màu, font, khoảng cách, component, bố cục | [design/](#thiết-kế-docsdesign) |

## Tính năng (`docs/spec/features/`)

| File | Mã quy tắc | Nội dung |
|---|---|---|
| [actually-output.md](spec/features/actually-output.md) | `BR-AO` | Ma trận 4 ô: nhập nhanh, xếp ô, hạn chót bắt buộc, tự đẩy 3 ngày, quá hạn, xong/hoàn lại |
| [penalties.md](spec/features/penalties.md) | `BR-PEN` | Thưởng – phạt mặc định và riêng, chịu phạt, huỷ phạt sau sync |
| [pomodoro.md](spec/features/pomodoro.md) | `BR-POM` | Việc nhỏ hằng ngày, qua ngày 00:00, đồng hồ 2 chế độ, chuông, bộ đếm phiên |
| [timetable.md](spec/features/timetable.md) | `BR-TKB` | Thời khoá biểu: nhiều lịch, 4 buổi, đầu việc, rà soát, kích hoạt, lưới tuần |
| [timetable-import.md](spec/features/timetable-import.md) | `BR-TKB` | Nhập TKB từ `.xlsx` / `.csv` / `.ics` / `.pdf`, đoán bố cục, đổi tiết sang giờ |
| [ai-reading.md](spec/features/ai-reading.md) | `BR-AI` | Đọc ảnh TKB bằng AI: API key khoá bằng PIN AI, hoặc AI cài trên máy |
| [roadmap.md](spec/features/roadmap.md) | `BR-RM` | Lộ trình dài hạn tự xếp vào khoảng trống, quỹ giờ tuần |
| [goals.md](spec/features/goals.md) | `BR-GOAL` | Cây mục tiêu năm → 3 tháng → tuần, tiến độ |
| [diary.md](spec/features/diary.md) | `BR-DIA` | Nhật ký PIN 6 số, mã hoá, mã khôi phục, tự khoá 60 s |
| [notes.md](spec/features/notes.md) | `BR-NOTE` | Ghi chú Markdown, tự lưu, giữ cả hai bản khi sửa ở hai máy, thư mục `.md` hai chiều trên laptop |
| [sync-pairing.md](spec/features/sync-pairing.md) | `BR-SYN` | Ghép máy bằng QR, đồng bộ LAN, thu hồi |
| [sync-protocol.md](spec/features/sync-protocol.md) | (xem file chính) | Chi tiết giao thức: QR, TLS, mDNS, HLC, merge |
| [backup.md](spec/features/backup.md) | `BR-BAK` | File `.smbackup` mã hoá, khôi phục bằng gộp |
| [data-copies.md](spec/features/data-copies.md) | `BR-COPY` | Bản sao tự động (Windows), hỏi khôi phục khi app trống |
| [reminders.md](spec/features/reminders.md) | `BR-REM` | Nhắc trước sự kiện thời khoá biểu và hạn chót, công tắc từng loại, chạy ngầm và tự mở cùng Windows |
| [settings.md](spec/features/settings.md) | `BR-SET` | Trang Cài đặt, hộp chào mừng, cài đặt nào đồng bộ |
| [mobile-android.md](spec/features/mobile-android.md) | `BR-MOB` | Giao diện điện thoại, widget, đồng bộ nền, phần riêng Android |
| [update-errlog.md](spec/features/update-errlog.md) | `BR-UPD` | Tự cập nhật Android từ GitHub Releases, nhật ký lỗi, xuất báo cáo |
| [mcp.md](spec/features/mcp.md) | `BR-MCP` | App AI trên máy (Claude Desktop, Claude Code, Cursor, Gemini CLI, Antigravity) dùng dữ liệu qua MCP: pipe riêng, tự kết nối, hoàn lại TKB, vùng cấm |
| [theme.md](spec/features/theme.md) | `BR-THEME` | Giao diện của riêng bạn: AI / mẫu / chỉnh tay, ảnh, phiên bản, khôi phục mặc định |

## Thiết kế (`docs/design/`)

| File | Nội dung |
|---|---|
| [principles.md](design/principles.md) | Triết lý sản phẩm và UX, hệ quả cho tính năng mới |
| [colors.md](design/colors.md) | Token màu, ý nghĩa, chỗ dùng, Nên / Không nên |
| [shape-type-spacing.md](design/shape-type-spacing.md) | Font, cỡ chữ, khoảng cách, bo góc, bóng, breakpoint |
| [components.md](design/components.md) | Class CSS và component Svelte dùng lại được |
| [layout-motion.md](design/layout-motion.md) | Vỏ desktop / điện thoại, kéo thả và cách thay thế, chuyển động |
| [accessibility.md](design/accessibility.md) | Trợ năng, quy ước `data-id` cho test |
| [new-feature-checklist.md](design/new-feature-checklist.md) | Checklist trước khi ship màn hình / tính năng mới |

## Tài liệu khác trong repo

| Ở đâu | Là gì |
|---|---|
| `webNOcode_for_SM/`: `WebNOcode_ideas.md`, `WebNOcode_tech.md`, `WebNOcode_DesignSystem.md`, `WebNOcode_FE/` | Spec gốc và mockup ban đầu. **Cố định, không sửa.** Chỗ code khác chúng ghi ở [deviations.md](spec/deviations.md) |
| `.claude/skills/verify-self-manager/features/` | Công thức chạy app thật để chứng minh từng tính năng. Spec chỉ link tới, không chép lại |
| `webSuport_Self_Manager/` | Trang tải app (HTML/CSS/JS thuần), tự lên Cloudflare Pages khi push `main`. Xem [web.md](web.md) |

## Giữ tài liệu khớp code

- Thêm tính năng: tạo `spec/features/<tên>.md` theo khung trong [overview.md](spec/overview.md),
  thêm tiền tố mã quy tắc vào bảng ở đó, thêm một dòng vào bảng tính năng ở file này.
- Đổi hành vi: sửa mục `Quy tắc` / `Hành vi` của file tính năng trong cùng commit với code.
- Thêm / đổi command hoặc bảng: cập nhật [commands.md](spec/commands.md) / [data-model.md](spec/data-model.md).
- Sửa xong một lỗi trong [deviations.md](spec/deviations.md): xoá dòng đó.
- Đổi màu, component, bố cục: cập nhật file tương ứng trong `design/`.
