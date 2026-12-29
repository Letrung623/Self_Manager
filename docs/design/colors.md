---
summary: Toàn bộ token màu (CSS custom property) của Self Manager, nghĩa, chỗ dùng và quy tắc dùng màu.
code: [ui/src/base.css, ui/src/mobile/mobile.css, ui/src/mobile/moveTask.ts, ui/src/lib/noteLooks.ts, ui/src/mobile/route.ts, ui/src/mobile/CalendarScreen.svelte, crates/app/gen/android/app/src/main/res/values/colors.xml]
related: [principles.md, shape-type-spacing.md, components.md, accessibility.md]
---
# Màu sắc

Mọi màu khai báo một lần dưới dạng token (CSS custom property, biến CSS) ở `:root` trong
[`ui/src/base.css`](../../ui/src/base.css). Vỏ điện thoại thêm một bộ alias dưới `.dt-app` trong
[`ui/src/mobile/mobile.css`](../../ui/src/mobile/mobile.css). Tên token là tiếng Việt không dấu.

**Giá trị dưới đây là giao diện mặc định (sáng).** Người dùng đổi được token qua
[giao diện của riêng họ](../spec/features/theme.md), kể cả nền tối, nên CSS mới phải theo mục 11. App không
theo `prefers-color-scheme` của hệ điều hành.

Số lần dùng (`var(--x)`) đếm trong `ui/src` ở bản 0.3.0, chỉ để biết token nào là chính.

## 1. Nền và mặt (surfaces)

| Token | Hex | Nghĩa tên | Dùng cho | Lần dùng |
|---|---|---|---|---|
| `--nen` | `#FFFBF2` | nền | Nền trang (kem ấm), đầu trang, bottom sheet | 7 |
| `--be-mat` | `#FFFFFF` | bề mặt | Thẻ `.the`, ô nhập, nút phụ, thanh bên | 17 |
| `--be-mat-2` | `#FBF6EA` | bề mặt 2 | Mặt phụ: chip trung tính, chân hộp thoại, hover menu, ô bộ đếm | 20 |
| `--trong` | `#FFFFFF` | trắng ("trong") | Chữ trên nền đậm (nút chính, chip đỏ, khối lịch) | 15 |
| `--mo-nen` | `rgba(28,43,45,.42)` | mờ nền | Lớp phủ sau hộp thoại `.o-bat-len` | 1 |

## 2. Chữ (text)

| Token | Hex | Nghĩa tên | Dùng cho | Lần dùng |
|---|---|---|---|---|
| `--chu` | `#1C2B2D` | chữ | Chữ chính; cũng là màu viền/bóng cứng của thứ cần nổi (`nut-vang`, `dai-thuong`, hộp thoại) | 48 |
| `--chu-phu` | `#66716F` | chữ phụ | Mô tả `.mo-ta`, `.nho`, tiêu đề cột bảng, menu chưa chọn | 21 |
| `--chu-nhat` | `#9AA3A0` | chữ nhạt | Tay nắm ⋮⋮, gợi ý thả, việc đã xong (gạch ngang), giờ trên trục lịch | 9 |

## 3. Viền (borders)

| Token | Hex | Nghĩa tên | Dùng cho | Lần dùng |
|---|---|---|---|---|
| `--vien` | `#ECE4D2` | viền | Viền thẻ, đường kẻ chia dòng, đường lưới lịch | 40 |
| `--vien-dam` | `#D9CFBA` | viền đậm | Viền ô nhập, nút phụ, ô tick, vùng thả file (nét đứt) | 19 |

## 4. Màu thương hiệu và nhấn

| Token | Hex | Nghĩa tên | Dùng cho | Lần dùng |
|---|---|---|---|---|
| `--chinh` | `#0EA593` | chính (xanh ngọc) | Nút chính `.nut`, ô tick đã chọn, công tắc bật, vòng Pomodoro, viền focus | 19 |
| `--chinh-dam` | `#0A7F72` | chính đậm | Viền + bóng cứng của `.nut`, chữ trên nền `--chinh-nhat` | 9 |
| `--chinh-nhat` | `#D7F5EF` | chính nhạt | Vòng focus ô nhập, phiên đang chạy, việc nhỏ đang làm, chip xanh | 10 |
| `--nhan` | `#DDF24A` | nhấn (vàng chanh) | **Đang chọn / nổi bật**: menu đang chọn, tab điện thoại đang chọn, ngày hôm nay, chip phiên, `nut-vang`, dải thưởng | 15 |
| `--nhan-nhat` | `#F5FBC9` | nhấn nhạt | Cột hôm nay trên lịch, cột thưởng, mã khôi phục, mục đang chọn ở danh sách xem lại | 7 |
| `--vang` | `#FFC93C` | vàng | **Chưa dùng ở đâu** (giữ từ mockup) | 0 |
| `--vang-nhat` | `#FFF2C7` | vàng nhạt | Chip vàng `.chip-vang` (cảnh báo nhẹ, "kiểm tra lại giờ"), tầng mục tiêu tuần | 4 |

## 5. Trạng thái (status)

| Token | Hex | Nghĩa tên | Dùng cho | Lần dùng |
|---|---|---|---|---|
| `--nguy-hiem` | `#E5483D` | nguy hiểm | Chữ lỗi, nút xoá `.nut-nguy`, nút xác nhận nguy hiểm trong `ConfirmDialog` | 24 |
| `--thanh-cong` | `#18A558` | thành công | Đèn xanh "Đã đồng bộ" `.den-xanh` | 1 |

Cảnh báo/quá hạn dùng màu ô Deadline (`--o-deadline`, `--o-deadline-nhat`), không có token
"warning" riêng.

## 6. Bốn ô ma trận Actually Output (`--o-*`)

Mỗi ô có một màu đậm (viền, vạch, số đếm, nút chuyển ô) và một màu nhạt (nền ô).

| Ô | Token đậm | Hex | Token nhạt | Hex | Class |
|---|---|---|---|---|---|
| Deadline | `--o-deadline` | `#EF4638` | `--o-deadline-nhat` | `#FFE8E5` | `.mt-deadline`, `.nen-deadline` |
| Quan trọng | `--o-quan-trong` | `#F59A0B` | `--o-quan-trong-nhat` | `#FFF1D3` | `.mt-quan-trong`, `.nen-quan-trong` |
| Không quan trọng lắm | `--o-khong-qt` | `#3D7FF2` | `--o-khong-qt-nhat` | `#E4EEFF` | `.mt-khong-qt`, `.nen-khong-qt` |
| Nhờ người khác | `--o-nho` | `#8C949B` | `--o-nho-nhat` | `#EEF0F2` | `.mt-nho`, `.nen-nho` |

Dùng thêm ngoài ma trận: `--o-deadline` cho chip "Quá hạn" `.chip-do`, viền việc quá hạn,
dải phạt `.dai-phat`; `--o-deadline-nhat` cho nền cảnh báo `.canh-bao-full`, cột phạt;
`--o-khong-qt-nhat` cho dòng kẻ giấy nhật ký `.giay-ke`.

Widget Android vẽ lại 4 ô bằng hex cứng trong `res/drawable/widget_tile_*.xml` (cùng giá trị màu nhạt)
và nền `widget_bg` = `#FFFBF2`, chữ `widget_ink` = `#1C2B2D` trong
`crates/app/gen/android/app/src/main/res/values/colors.xml`. Đổi token thì đổi cả ở đó.

## 7. Bốn buổi trong ngày (`--buoi-*`)

| Token | Hex | Buổi | Dùng cho |
|---|---|---|---|
| `--buoi-sang` | `#FFF5D1` | Sáng | Nhãn buổi trên lưới TKB, nền nhóm buổi trên lịch điện thoại, chú giải |
| `--buoi-chieu` | `#E3F6EF` | Chiều | như trên |
| `--buoi-toi` | `#ECEAFF` | Tối | như trên |
| `--buoi-khuya` | `#E4E8F3` | Khuya | như trên |

## 8. Bảng màu đầu việc (`--dm-1` … `--dm-9`)

Đầu việc (category) lưu màu là **số nguyên 1–9**, UI ghép thành `var(--dm-N)` hoặc class `.dm-N`
(đặt `background` và `border-color`). Khối lịch dùng chữ `--trong` trên nền này.

| Token | Hex | Token | Hex | Token | Hex |
|---|---|---|---|---|---|
| `--dm-1` | `#19B3C9` | `--dm-4` | `#4F5BD5` | `--dm-7` | `#F2643D` |
| `--dm-2` | `#8B5CF6` | `--dm-5` | `#22A55B` | `--dm-8` | `#9BB51A` |
| `--dm-3` | `#EC4899` | `--dm-6` | `#F59E0B` | `--dm-9` | `#0EA5E9` |

`--dm-1` là mặc định khi thiếu đầu việc. Lộ trình mượn `.chu-dm-9` / `.chu-dm-6` / `.chu-dm-5` làm màu
chữ cho 3 mức ưu tiên "Ít quan trọng" / "Quan trọng" / "Rất quan trọng" (luôn kèm nhãn chữ).

## 9. Alias của vỏ điện thoại (`.dt-app`)

Khai báo trong [`mobile.css`](../../ui/src/mobile/mobile.css), chỉ có hiệu lực bên trong `.dt-app`.
Trừ `--mo`, mỗi alias **trỏ thẳng** tới token gốc, chỉ là tên ngắn:

| Alias | Hex | Bằng token gốc |
|---|---|---|
| `--mat` / `--mat2` | `#FFFFFF` / `#FBF6EA` | `--be-mat` / `--be-mat-2` |
| `--phu` / `--nhat` | `#66716F` / `#9AA3A0` | `--chu-phu` / `--chu-nhat` |
| `--vien2` | `#D9CFBA` | `--vien-dam` |
| `--do` / `--do-nhat` | `#EF4638` / `#FFE8E5` | `--o-deadline` / `--o-deadline-nhat` |
| `--cam` / `--cam-nhat` | `#F59A0B` / `#FFF1D3` | `--o-quan-trong` / `-nhat` |
| `--lam` / `--lam-nhat` | `#3D7FF2` / `#E4EEFF` | `--o-khong-qt` / `-nhat` |
| `--xam` / `--xam-nhat` | `#8C949B` / `#EEF0F2` | `--o-nho` / `-nhat` |
| `--mo` | `rgba(20,30,31,.45)` | gần `--mo-nen` (khác chút độ mờ), nền sau bottom sheet |

Màu 4 bảng trên điện thoại lấy từ `BOARDS` trong [`moveTask.ts`](../../ui/src/mobile/moveTask.ts)
(`color` / `light` = `var(--do)`…). Màu nền icon trang "Thêm" ở `MORE_PAGES` trong
[`route.ts`](../../ui/src/mobile/route.ts).

Trong code điện thoại mới: dùng alias ngắn cho khớp code xung quanh. Trong code dùng chung hai vỏ
(`pages/`, `components/`): **chỉ dùng token gốc**, vì alias không tồn tại trên desktop.

## 10. Quy tắc

**Nên**
- Luôn dùng `var(--token)`. Màu động (đầu việc, ô) truyền qua biến cục bộ: `style="--mau:{b.color}"`
  rồi CSS dùng `var(--mau)` (mẫu trong `TodayScreen.svelte`, `CalendarScreen.svelte`).
- Hành động chính → `--chinh`. Đang chọn / hôm nay / điểm nhấn vui → `--nhan`. Nguy hiểm → `--nguy-hiem`.
  Quá hạn / phạt → `--o-deadline`.
- Thứ cần nổi kiểu "sticker": viền `--chu` + bóng cứng `N px N px 0 var(--chu)` (xem
  [shape-type-spacing.md](shape-type-spacing.md)).
- Màu nhạt làm nền, màu đậm làm viền/vạch/chữ số đếm, giống ô ma trận.
- Trạng thái luôn kèm chữ hoặc ký hiệu (xem [accessibility.md](accessibility.md)).
- Cần màu mới: thêm token vào `:root` của `base.css` với tên tiếng Việt, cập nhật file này.

**Không nên**
- Không hardcode hex/rgba trong `.svelte` hay CSS mới. Ngoại lệ có chủ ý: chữ trắng trên màu ô ma trận và
  màu đầu việc (không đổi theo giao diện), màu ghi chú ([`noteLooks.ts`](../../ui/src/lib/noteLooks.ts), mục 12), mã QR, nút "Khôi phục mặc định".
- Không dùng `--nhan` (vàng chanh) làm màu chữ trên nền trắng: tương phản kém. Nó chỉ là nền.
- Không dùng màu ô ma trận cho nghĩa khác (đỏ Deadline không phải "lỗi form", lỗi dùng `--nguy-hiem`).
- Không thêm gradient hay màu ngoài bảng; không đổi `--chinh` / `--nhan` (nhận diện của app).
- Không viết style màu inline lặp lại; nếu lặp ≥ 2 lần thì tạo class.

## 11. CSS phải đổi được theo giao diện

Core đặt lại các token này theo giao diện người dùng chọn. Giá trị mặc định ở `:root`:

| Token | Mặc định | Dùng cho |
|---|---|---|
| `--tren-chinh`, `--tren-nhan`, `--tren-chu`, `--tren-nguy` | `#FFF`, `#1C2B2D`, `#FFF`, `#FFF` | Chữ trên nền `--chinh`, `--nhan`, `--chu`, `--nguy-hiem` |
| `--nhan-tren-chu` | `#DDF24A` | Màu nhấn làm chữ trên nền `--chu` |
| `--ti-bo`, `--ti-chu` | `1` | Nhân với bo góc và cỡ chữ: `calc(12px * var(--ti-bo))` |
| `--day-vien`, `--kieu-vien` | `1.5px`, `solid` | Viền chuẩn. Ô nhập, nút phụ: `max(1px, var(--day-vien))` để không mất viền |
| `--dam-1`, `--dam-2` | `800`, `700` | Độ đậm `h1` và `h2`/`h3` |

- Đặt chữ trên nền màu đậm thì dùng `--tren-*` tương ứng, không dùng `--trong` hay `--chu`.
- `--trong` chỉ dùng trên màu không đổi (ô ma trận, đầu việc).
- Câu báo trống mới: thêm class `o-rong` (điện thoại: `rong`) để sticker "chỗ đang trống" hiện được.

## 12. Màu ghi chú

Ghi chú có 7 màu và 5 chủ đề, khai báo ở [`noteLooks.ts`](../../ui/src/lib/noteLooks.ts), không phải ở `:root`. `noteStyle(id)` trả về các token
`--be-mat`, `--be-mat-2`, `--chu`, `--chu-phu`, `--vien`, `--chinh`… để đặt lên phần tử là ghi chú, nên CSS bên trong ghi chú vẫn chỉ
dùng token như mọi chỗ khác. Chúng không đổi theo giao diện người dùng chọn. Hình của chủ đề là gradient hoặc SVG trong file, nhạt vừa đủ để
chữ trên đó vẫn đạt 4,5:1 (`noteLooks.test.ts` kiểm tra).
