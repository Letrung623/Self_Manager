---
summary: Font, thang cỡ chữ, độ đậm, khoảng cách, bo góc, viền, bóng, z-index và breakpoint đang dùng trong UI.
code: [ui/src/base.css, ui/src/mobile/mobile.css, ui/src/main.ts, ui/package.json, ui/src/mobile/BottomSheet.svelte, ui/src/mobile/MobileApp.svelte]
related: [colors.md, components.md, layout-motion.md]
---
# Hình khối, chữ, khoảng cách

Chỉ có vài token kích thước (`--bo`, `--bo-nho`, `--bong`, `--bong-lon`, `--font`). Phần còn lại là
giá trị viết thẳng trong CSS; bảng dưới liệt kê **giá trị phổ biến thật sự** để dùng lại, đừng chế số mới.
Số lần đếm trong `ui/src` bản 0.3.0.

## 1. Font

- **Be Vietnam Pro**, bundle offline qua gói npm `@fontsource/be-vietnam-pro` (khai báo ở
  [`ui/package.json`](../../ui/package.json), import ở [`ui/src/main.ts`](../../ui/src/main.ts)).
  Không gọi Google Fonts.
- Đã nạp 5 độ đậm: **400, 500, 600, 700, 800**. Dùng độ đậm khác (300, 900) sẽ bị trình duyệt giả lập.
- Token: `--font: "Be Vietnam Pro", "Segoe UI", system-ui, sans-serif`.
- Font mono duy nhất: mã khôi phục `.ma-khoi-phuc` dùng `ui-monospace, Consolas, monospace`.
- Số đếm ngược và giờ trên trục lịch dùng `font-variant-numeric: tabular-nums` để không nhảy.

## 2. Thang cỡ chữ

Gốc: `body { font-size: 15px; line-height: 1.5 }`. Tiêu đề `line-height: 1.25`.

| Vai trò | Cỡ | Đậm | Ở đâu |
|---|---|---|---|
| Số Pomodoro | 62px (50px ≤ 900px) | 800, `letter-spacing: -0.04em` | `.so-lon` |
| Ngày trong nhật ký | 34px | 800 | `.trang-vo-ngay .so` |
| Tiêu đề trang `h1` | 26px (22px ≤ 900px; 24px trên điện thoại) | 800, `letter-spacing: -0.02em` | `.tieu-de-trang h1`, `.tieu-de h1` |
| Số PIN | 22px | 700 | `.ban-phim button` |
| Ô số phút Pomodoro | 30px (điện thoại 24px) | 800 | `.phien-so input` |
| Tiêu đề thẻ/hộp thoại `h2` | 18px (sheet: 19px) | 700 (sheet: 800) | `.the-tieu-de h2`, `.o-bat-len-dau h2` |
| Tên logo, mục tiêu năm | 17px | 800 | `.logo-chu`, `.muc-nam` |
| Chữ thường, `h3` | 15px | 400 / `h3` 700 | `body`, `.o-ma-tran-dau h3` |
| Ô nhập điện thoại | 16px | 400 | `.dt-app .o` (16px để Android không tự zoom) |
| Mô tả | 14px | 400 | `.mo-ta` |
| Nhãn trường | 13px | 700 | `.nhan-o` |
| Chữ nhỏ, gợi ý | 12.5px | 400 | `.nho`, `.goi-y`, `.nut-nho` |
| Chip, tiêu đề cột bảng | 12px | 700 | `.chip`, `.bang th` (chữ hoa, `letter-spacing: .04em`) |
| Nhãn tab điện thoại | 11.5px | 600 | `.tab button` |

Phổ biến nhất: 12, 12.5, 13, 13.5, 22px. Tránh cỡ lẻ mới (như 14.2px).

**Độ đậm:** 700 là mặc định cho nút, nhãn, chip (44 lần); 600 cho tên việc, mục menu (21);
800 cho tiêu đề lớn và số (22); 500 hiếm (3). Chữ thường 400.

## 3. Khoảng cách

Không có token; dùng thang sau (đơn vị px).

| Mục | Giá trị |
|---|---|
| `gap` phổ biến | 4, 6, **8**, **10**, **12**, 14, 16, 18 (8 và 10 nhiều nhất) |
| Đệm trang desktop | `.trang`: `26px 30px 60px`; ≤ 900px: `18px 14px 50px`; `gap: 20px` giữa khối |
| Đệm vùng cuộn điện thoại | `16px` hai bên (cộng `safe-area-inset`), `gap: 14px` |
| Đầu trang | desktop `16px 30px`; ≤ 900px `12px 16px` |
| Thẻ `.the` | `padding: 18px`, tiêu đề cách nội dung `14px` |
| Hộp thoại | đầu/chân `14–16px 20px`, thân `18px 20px`, `gap: 14px` |
| Nút | `.nut` `10px 18px`, `.nut-phu` `9px 16px`, `.nut-nho` `4px 10px` |
| Ô nhập | `.o-dien` `9px 12px`; `.dt-app .o` `10px 13px` |
| Dòng danh sách | `10–12px` dọc (`.dong-cai-dat`, `.dong-viec-nho`) |

## 4. Viền

- **1.5px** (`var(--day-vien) var(--kieu-vien)`) là chuẩn (42 lần) cho thẻ, nút, ô nhập, đường chia đầu trang.
- **1px** cho kẻ dòng bên trong danh sách/bảng (`border-bottom: 1px solid var(--vien)`).
- **2px** cho ô tick, vòng chấm PIN, khối lịch tự xếp (nét đứt), vùng thả file (nét đứt).
- Nét đứt (`dashed`) = "chỗ trống để thả / thứ tạm": `.goi-y-tha`, `.vung-tha-file`, `.buoi-xep`,
  `.khoi-lich.lo-trinh`, `.rong` trên điện thoại.
- Viền trái 5px màu = đánh dấu loại: toast (`--nhan`), nút chọn ô trên điện thoại (`--mau`).

## 5. Bo góc

Mọi bo góc (trừ 99px, 50%) và cỡ chữ viết dạng `calc(Npx * var(--ti-bo))` / `calc(Npx * var(--ti-chu))` để
[giao diện riêng](../spec/features/theme.md) co giãn được. Số trong bảng là giá trị mặc định.

| Token / giá trị | Dùng cho |
|---|---|
| `--bo` = 14px | Thẻ `.the` |
| `--bo-nho` = 9px | **Không dùng qua biến** (giá trị 9px viết thẳng ở `.nut-icon`, `.chon-che-do label`) |
| 99px | Mọi thứ dạng viên thuốc (pill): chip, công tắc, số đếm, thanh tiến độ (17 lần) |
| 11px | Nút desktop `.nut`, `.nut-phu`, mục menu, thẻ việc |
| 10px | Ô nhập `.o-dien` |
| 12px | Nút và ô nhập điện thoại, dòng thiết bị, phiên (17 lần) |
| 16px | Ô ma trận, lưới lịch, khu đã xong, thẻ điện thoại `.the-dt` |
| 18px | Hộp thoại `.o-bat-len-than` |
| 24px | Góc trên bottom sheet |
| 8px / 7px / 6px | Nút nhỏ, ô tick (6px), khối lịch (8px) |
| 50% | Chấm tròn: đèn đồng bộ, chấm PIN, bộ đếm phiên |

Quy tắc nhỏ: vật càng lớn bo càng nhiều; desktop 11px, điện thoại 12px cho nút.

## 6. Bóng

Hai kiểu bóng, đừng trộn kiểu thứ ba:

**Bóng mềm (token)**
- `--bong`: `0 1px 0 rgba(28,43,45,.04), 0 6px 18px -8px rgba(28,43,45,.18)` — thẻ, thẻ việc,
  mục tiêu năm, lựa chọn đang bật.
- `--bong-lon`: `0 24px 60px -20px rgba(28,43,45,.35)` — hộp thoại, toast, thanh bên trượt ra.

**Bóng cứng lệch (offset shadow, không mờ)** — chữ ký phong cách của app:
- Nút bấm được: `0 3px 0 var(--chinh-dam)` (`.nut`), `0 3px 0 var(--chu)` (`.nut-vang`). Khi hover
  nút lún xuống: `transform: translateY(1px)` và bóng còn 2px.
- "Sticker" nổi bật: `3px 3px 0 var(--chu)` (ưu tiên đang chọn, chip kéo), `4px 4px 0 var(--chu)`
  (dải thưởng), `4px 4px 0 var(--m)` (bảng ma trận điện thoại theo màu ô), `5px 5px 0 var(--nhan)`
  (ổ khoá nhật ký).

Hộp thoại desktop có viền `1.5px solid var(--chu)` cộng `--bong-lon`.

## 7. z-index

| Giá trị | Lớp |
|---|---|
| 1 | Lớp phủ trong khung quét QR (`DevicePairing.svelte`) |
| 5 | Đầu trang desktop `.dau-trang` (sticky) |
| 40 | Thanh bên trượt ra khi ≤ 900px |
| 50 | Hộp thoại `.o-bat-len`, bottom sheet `.man`, bóng kéo `.bong-keo` |
| 60 | Hộp thoại `.o-bat-len` bên trong vỏ điện thoại (nằm trên sheet) |
| 70 | Toast điện thoại `.thong-bao` |
| 80 | Toast desktop `.thong-bao-nho` |

Lớp mới chọn trong thang này, không dùng 9999.

## 8. Breakpoint

- **Một breakpoint duy nhất: 900px.** `@media (max-width: 900px)` gom mọi cột về 1, ẩn tay nắm kéo,
  hiện nút thay thế (`.chuyen-o`, `.len-xuong`), thanh bên thành ngăn kéo.
  `@media (min-width: 901px)` ẩn `.chi-dt`.
- Helper: `.an-dt` (ẩn khi ≤ 900px), `.chi-dt` (chỉ hiện khi ≤ 900px).
- Vỏ điện thoại **không** chọn theo breakpoint mà theo nền tảng (xem [layout-motion.md](layout-motion.md)).
  Nhưng các trang desktop nhúng trong vỏ điện thoại vẫn ăn luật ≤ 900px vì màn hẹp.
- Cửa sổ Windows mặc định 1280×840 (`crates/app/tauri.conf.json`).
- Điện thoại tôn trọng tai thỏ/thanh hệ thống bằng `env(safe-area-inset-*)` (vỏ tự thêm
  `viewport-fit=cover`).

## 9. Kích thước chạm

- Điện thoại: tối thiểu **44px** cho nút, ô nhập (46px), tab (52px), nút icon (44×44).
- Desktop: `.nut-icon` 32×32, ô tick 20×20, nút chuyển ô 24×24 (chuột, chấp nhận nhỏ hơn).

## 10. Biểu tượng

Không dùng thư viện icon. Desktop dùng ký tự Unicode/emoji (◩ ⏱ ▦ 🧭 ◎ ✎ ⚙ ✕ ⋮⋮ 🎁 ⚡ ⏰ 👤 ↪ 🔁 ✓).
Thanh tab điện thoại dùng SVG nét (24×24, `stroke-width: 1.9`, bo tròn) viết inline trong
[`route.ts`](../../ui/src/mobile/route.ts). Icon mới: chọn ký tự cùng họ hoặc SVG nét cùng thông số.
