---
summary: Quy ước trợ năng (accessibility) và quy ước data-id cho test - nhãn tiếng Việt, focus, bàn phím, trạng thái không chỉ bằng màu.
code: [ui/index.html, ui/src/base.css, ui/src/mobile/mobile.css, ui/src/components/ConfirmDialog.svelte, ui/src/mobile/BottomSheet.svelte, ui/src/mobile/MobileApp.svelte, ui/src/mobile/TodayScreen.svelte, ui/src/pages/ActuallyOutputPage.svelte, .claude/skills/verify-self-manager/features/README.md]
related: [principles.md, components.md, layout-motion.md, new-feature-checklist.md]
---
# Trợ năng và `data-id`

Spec gốc yêu cầu: *labelled controls; state never shown by colour alone; keyboard and touch
alternatives exist for drag and drop*. Thêm một lý do thực tế: công cụ kiểm thử
(`verify-self-manager`, Testing Library) **đọc UI qua cây accessibility** (cây trợ năng), không qua ảnh
chụp. Nhãn tốt thì test viết được; nhãn thiếu thì test phải dò mò.

## 1. Ngôn ngữ

- `<html lang="vi">` ở [`ui/index.html`](../../ui/index.html). Mọi accessible name (tên trợ năng: chữ mà
  trình đọc màn hình đọc và test dùng để tìm nút) là **tiếng Việt có dấu**, khớp chữ trên UI.
- Test tìm theo tên chính xác, vd `getByRole('button', { name: 'Xuất báo cáo lỗi' })`. Đổi chữ nút là
  phải sửa test và recipe verify.

## 2. Đặt nhãn

| Loại điều khiển | Cách đặt nhãn | Mẫu trong code |
|---|---|---|
| Ô nhập có nhãn hiện | `<label class="nhan-o" for="id">` + `id` trên ô | Mọi hộp thoại (64 nhãn đều có `for`) |
| Ô nhập không có nhãn hiện | `aria-label` | `aria-label="Tên việc mới"` (nhập nhanh điện thoại) |
| Nút chỉ có ký hiệu (✕ ✎ ⋯ ↑ ↓ ☰ ＋) | `aria-label` | `aria-label="Đóng"`, `aria-label="Chuyển ô"`, `aria-label="Thêm việc"` |
| Nút tick xong | `aria-label` có tên việc | `aria-label="Đánh dấu xong “{task.title}”"` |
| Công tắc `.cong-tac` | `aria-label` trùng tiêu đề dòng | `aria-label="Tự cập nhật phiên bản mới"` |
| Ô màu, nút chọn màu | `aria-label="Màu {c}"` | Chọn màu đầu việc |
| Emoji mang nghĩa (🎁 ⚡) | `title` ("Có thưởng", "Có phạt") | Thẻ việc |
| Hình trang trí | `alt=""` / `aria-hidden="true"` | Logo desktop, icon SVG tab, bóng kéo |
| Vùng | `role="region"` + `aria-label` | Mỗi ô ma trận (`aria-label="Deadline"`) |
| Nhóm có thao tác cử chỉ | `role="group"` + `aria-label` nói cách dùng | "Các ô việc, vuốt trái hoặc phải để đổi ô" |

## 3. Vai trò và trạng thái ARIA đang dùng

- Hộp thoại và sheet: `role="dialog"`, `aria-modal="true"`, `aria-labelledby="<id>-tieu-de"`.
- Toast: `role="status"`. Lỗi trong sheet điện thoại: `role="alert"`.
- Tab dưới điện thoại: `aria-current="page"` (là nút, **không** phải `role="tab"`).
- Hàng chọn ô ma trận điện thoại và chế độ lịch: `role="tablist"` / `role="tab"` + `aria-selected`.
- Nút bật/chọn trong sheet: `aria-pressed` (chọn ô, chọn ngày, chọn đầu việc).
- Mở/đóng khu: `aria-expanded` (nút "Đã xong" điện thoại).

## 4. Focus

- **Điện thoại:** `.dt-app button/input/textarea:focus-visible` → viền `3px solid var(--chinh)`,
  lệch 2px ([`mobile.css`](../../ui/src/mobile/mobile.css)).
- **Desktop:** không có luật `:focus-visible` chung; nút dùng viền mặc định của WebView2. Ô `.o-dien`
  tắt outline nhưng thay bằng viền `--chinh` + vòng `--chinh-nhat`, nên vẫn thấy focus.
- **Không được** đặt `outline: none` mà không thay bằng dấu hiệu khác.
- Hiện chưa có quản lý focus: mở hộp thoại không tự đưa focus vào trong, đóng không trả focus về,
  không có focus trap (`.focus()`, `autofocus`, `tabindex` đều không dùng). Màn mới nên tự đưa focus
  vào ô đầu tiên của hộp thoại.

## 5. Bàn phím

- **Escape** đóng hộp thoại/sheet (mỗi trang nghe `keydown` trên `window`; `ConfirmDialog` bắt ở pha
  capture nên đóng trước). **Enter** trong ô nhập là lưu/thêm.
- Phần tử bấm được phải là `<button>` (hoặc `input`, `label`), không gắn `onclick` lên `div`. Danh sách
  "Thêm", sự kiện lịch, chip chờ xếp đều là `<button>`.
- Kéo thả có thay thế bằng nút (xem [layout-motion.md](layout-motion.md) §4). Ma trận desktop hiện
  `.chuyen-o` khi thẻ có focus (`:focus-within`).
- PIN nhật ký nhận cả bàn phím số thật lẫn bàn phím trên màn hình `.ban-phim`.

## 6. Trạng thái không chỉ bằng màu

Luôn có chữ, ký hiệu hoặc hình dạng đi kèm màu:

| Trạng thái | Màu | Dấu hiệu không phải màu |
|---|---|---|
| Quá hạn | Viền/chip đỏ | Chip chữ "Quá hạn" |
| Ô ma trận | 4 màu ô | Tên ô ("Deadline", "Quan trọng"…) và số đếm |
| Đồng bộ | Đèn xanh/xám | Chữ "Đã đồng bộ" / "Mất kết nối"… (và `aria-label` khi chữ bị ẩn ≤ 900px) |
| Xong | Nền tick xanh | Dấu ✓ + gạch ngang tên |
| Đang làm (việc nhỏ) | Nền xanh nhạt | Chip "▶ đang làm" |
| Mức ưu tiên | Màu chữ | 1–3 vạch `.muc-uu-tien` + nhãn chữ |
| Đang chọn | Nền `--nhan` | `aria-current` / `aria-selected` / `aria-pressed` |
| Bước nhập TKB | Xanh/vàng | Số bước + ✓ |
| Khối lịch tự xếp | Viền đứt | Biểu tượng 🧭 và ghi chú "tự xếp từ Lộ trình" |
| Thiếu buổi | Chip đỏ | Chữ "Thiếu n buổi" |

Điểm còn yếu: nút `.chuyen-o` desktop chỉ là ô màu, tên nằm ở `title` ("Chuyển sang Deadline").

## 7. Quy ước `data-id`

`data-id` là mốc ổn định cho test và cho recipe verify; class CSS có thể đổi, `data-id` thì không.
Thứ tự ưu tiên selector khi test/verify (theo
[`verify-self-manager/features/README.md`](../../.claude/skills/verify-self-manager/features/README.md)):
**`data-id` → role + tên tiếng Việt → ref của snapshot**.

Đặt tên: tiếng Việt không dấu, kebab-case, **không đổi sau khi phát hành** (test và recipe dựa vào).

| Mẫu | Dùng cho | Ví dụ |
|---|---|---|
| `trang-<tên>` | Gốc mỗi trang/màn (kèm thuộc tính `data-page`) | `trang-lo-trinh`, `trang-hom-nay` |
| `menu-<tên>` | Mục menu desktop | `menu-lo-trinh` |
| `tab-<tên>` | Tab điện thoại | `tab-lich` |
| `di-<tên>` | Mục trong "Thêm" | `di-nhat-ky` |
| `nut-<hành động>` | Nút | `nut-them-nhanh`, `nut-mo-menu` |
| `o-<tên>` | Hộp thoại desktop **hoặc** ô nhập | `o-them-lo-trinh`, `o-nhap-nhanh` |
| `o-<hộp>-tieu-de` / `-dong` / `-huy` | Tiêu đề / nút ✕ / nút Hủy của hộp | `o-chon-han-dong` |
| `sheet-<tên>` | Bottom sheet | `sheet-chuyen-o` |
| `<tiền tố>-<trường>` | Trường trong một hộp, tiền tố 2–3 chữ | `ct-` chi tiết việc, `pk-` phạt kích hoạt, `vn-` việc nhỏ, `sk-` sự kiện, `dm-` danh mục, `lt-` lộ trình, `mt-` mục tiêu, `kp-` khôi phục, `s-` sheet chuyển ô, `k-` sheet lịch |
| `cd-<tên>` | Mọi thứ trong Cài đặt | `cd-cong-tac-cap-nhat`, `cd-xuat-bao-cao-loi` |
| `ds-<tên>` / `khu-<tên>` / `dai-<tên>` | Danh sách / khu vực / dải | `ds-cho-xep`, `khu-da-xong`, `dai-dang-chiu-phat` |
| `<loại>-{id}` | Dòng động | `viec-{id}`, `nut-xong-{id}`, `cho-xep-{id}` |

Thêm `data-feature="<tính năng>"` lên khối lớn để biết nó thuộc tính năng nào. Giá trị đang dùng:
`chung`, `actually-output`, `pomodoro`, `thoi-khoa-bieu`, `lo-trinh`, `muc-tieu`, `nhat-ky`, `cai-dat`
(có thể ghép nhiều, cách nhau dấu cách: `"cai-dat nhat-ky"`).

Lệch hiện có: ma trận desktop đặt `data-id={task.id}` (id thô) trong khi điện thoại dùng
`viec-{id}`. Dòng động mới hãy dùng dạng có tiền tố.

## 8. Lỗ hổng đã biết (nên sửa khi chạm vào)

- Nhiều `.nut-icon` thiếu `aria-label`: ✕ trong vài hộp thoại (`ActuallyOutputPage`, `PomodoroPage`,
  `RoadmapPage`, `SettingsPage`, `DiaryPage`, `GoalsPage`), ✎ (`RoadmapPage`, `TimetablePage`),
  ↑ ↓ … (`PomodoroPage`), ☰ `#nut-mo-menu` (`App.svelte`).
- `.o-tick` việc nhỏ Pomodoro không có nhãn; ở ma trận desktop chỉ có `title`.
- Menu desktop đánh dấu trang hiện tại bằng class `.dang-chon`, chưa có `aria-current`.
- Công tắc "Mở rộng thời gian làm việc" trong Cài đặt thiếu `aria-label`.
- Không có xử lý nút Back của Android cho hộp thoại/sheet.
- Sắp thứ tự việc nhỏ trên desktop chưa có đường bàn phím (↑ ↓ chỉ hiện ≤ 900px).
