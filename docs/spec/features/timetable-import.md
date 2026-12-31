---
summary: Nhập thời khoá biểu từ file .xlsx/.csv/.ics/.pdf ngay trên máy — nhận dạng loại file, đọc bảng, đoán bố cục, đổi tiết sang giờ, tạo lịch mới để rà soát.
code: [crates/core/src/import/mod.rs, crates/core/src/import/sources.rs, crates/core/src/import/layout.rs, crates/core/src/import/cells.rs, crates/app/src/reading.rs, crates/app/src/commands.rs, ui/src/pages/TimetablePage.svelte]
tables: [timetable, event, category]
related: [timetable.md, ai-reading.md]
---
# Thời khoá biểu — nhập từ file

File con của [timetable.md](timetable.md). Ảnh (.png/.jpg) không đọc ở đây mà qua AI: [ai-reading.md](ai-reading.md).

## Mục đích

Biến bản xuất lịch của trường (Excel, CSV, lịch .ics, bản in PDF) thành một lịch mới với các sự kiện có giờ,
**không cần mạng**, rồi để người dùng rà soát chỗ đọc chưa chắc.

## Hành vi

1. Desktop, bước 1, thẻ "Tải file lịch": kéo file vào vùng "Kéo file vào đây" (`aria-label="Thả file lịch vào đây"`)
   hoặc bấm "Chọn file" (`nut-chon-file`, hộp thoại hệ thống lọc `xlsx, csv, ics, pdf`). Trong lúc đọc nút ghi "Đang đọc...".
2. File kéo thả: UI chặn > 20 MB ("File lớn hơn 20 MB, app không đọc được"), rồi gửi bytes qua
   `stash_dropped_file` (header `file-name`); app ghi ra `<app_cache_dir>/dropped.<đuôi>` (đuôi ≤ 8 ký tự chữ số ASCII)
   và trả đường dẫn. File chọn bằng hộp thoại dùng thẳng đường dẫn.
3. `timetable.import {source}` → core đọc file, nhận loại, phân tích trong luồng nền
   ([`timetable_import`](../../../crates/core/src/import/mod.rs)).
4. Có ít nhất một sự kiện: trong một giao dịch tạo lịch mới (tên mặc định "Lịch tạo ngày dd/mm/yyyy"),
   tạo/tìm đầu việc theo tên môn, chèn sự kiện `source = 'import'`, phát `data_changed(timetable)`.
   Trả `{timetable, events, skipped}`; lịch **chưa** được kích hoạt.
5. UI sang bước 2 và toast "Đã nhập n buổi, hãy rà soát trước khi xong" hoặc
   "Đã nhập n buổi, bỏ qua m dòng chưa rõ"; danh sách dòng bị bỏ hiện trong hộp vàng (xem [timetable.md](timetable.md)).
6. Không đọc được gì: lỗi, không tạo lịch, vẫn ở bước 1 (người dùng tự chọn "Tự nhập tay").

## Quy tắc

- **BR-TKB-20 (gốc UC-08 E3) Loại và cỡ file.** Nhận theo đuôi **và** chữ ký đầu file
  ([`detect`](../../../crates/core/src/import/sources.rs)): `.xlsx` bắt đầu `PK\x03\x04`; `.pdf` bắt đầu `%PDF-`;
  `.png` chữ ký PNG; `.jpg/.jpeg` `FF D8 FF`; `.ics` là văn bản có `BEGIN:VCALENDAR`; `.csv` là văn bản.
  Văn bản = UTF-8 (bỏ BOM, không có NUL, không rỗng) hoặc UTF-16 LE/BE có BOM. Đuôi đúng mà nội dung sai → "hỏng".
  Đuôi khác (kể cả `.html`) → không hỗ trợ. File > 20 MB bị từ chối. Ảnh hợp lệ → lỗi `image_needs_ai`.
- **BR-TKB-21 (gốc BR-14) Đọc trên máy, lưu giờ không lưu tiết.** Không có lệnh mạng nào trong đường nhập file.
  Mỗi bản nháp (môn, thứ, giờ, phòng) thành một sự kiện: đầu việc = tên môn (≤ 100 ký tự, dùng lại đầu việc trùng tên
  không phân biệt hoa thường, tạo mới thì lấy màu ít dùng nhất), `note` = phòng (≤ 200 ký tự).
- **BR-TKB-22 (gốc BR-14) Tiết → giờ.** Khi nguồn chỉ có số tiết, dùng bảng ước lượng và đặt `needs_review = 1`:

  | Tiết | Giờ | Tiết | Giờ |
  |---|---|---|---|
  | 1 | 07:00–07:50 | 6 | 13:00–13:50 |
  | 2 | 07:55–08:45 | 7 | 13:55–14:45 |
  | 3 | 08:50–09:40 | 8 | 14:50–15:40 |
  | 4 | 09:50–10:40 | 9 | 15:45–16:35 |
  | 5 | 10:45–11:35 | 10 | 16:40–17:30 |

  Các tiết liên tiếp của cùng môn, cùng thứ, cùng phòng gộp thành một sự kiện (đầu tiết đầu → cuối tiết cuối);
  **5 và 6 không bao giờ gộp** (nghỉ trưa). Chuỗi tiết đọc được: `3;4;5;`, `1-3`; số dính do OCR được tách nếu là dãy
  tăng liên tiếp (`67` → 6,7; `8910` → 8,9,10; `42` → không hợp lệ). Có chữ cái → không phải ô tiết.
  Ví dụ: "Mạng máy tính, Thứ 4, tiết 1;2;, G8.104" → Thứ 4 07:00–08:45, phòng G8.104, "kiểm tra lại giờ".
- **BR-TKB-23 Nhận dạng thứ và giờ** ([`parse_weekday`, `parse_clock`](../../../crates/core/src/import/layout.rs)).
  Thứ (bỏ dấu, chữ thường): "Thứ 2"/"T2"/"Thứ Hai"/"2" → 1 … "Thứ 7"/"T7"/"Bảy" → 6; "CN"/"Chủ nhật"/"8"/"T8" → 7.
  Giờ: "7h30", "7g30", "7 giờ 30", "13:05:00" → HH:MM; phải có phần phút ("7" bị từ chối); giờ ≤ 23, phút ≤ 59.
- **BR-TKB-24 Đoán bố cục bảng** ([`layout::parse`](../../../crates/core/src/import/layout.rs)). File được đổi thành các ô
  (toạ độ + chữ). Tìm **hàng tiêu đề thứ**: hàng có ≥ 4 ô tên thứ thẳng cột liên tiếp (cột Chủ nhật chỉ nhận khi đúng là CN).
  Với mỗi hàng tiêu đề:
  - Có ô tiêu đề tên môn gần đó ("Tên học phần", "Tên môn", "Môn học", "Tên MH", "Tên NH"…) → **dạng danh sách**:
    mỗi dòng một môn, ô dưới cột thứ chứa số tiết; cột "Phòng…" (nếu có) cho phòng. Môn không có ô tiết nào → bỏ (`no_time`);
    ô dưới cột thứ không đọc được → bỏ (`unreadable`). Dạng hai hàng (hàng đầu là mã/tín chỉ) bỏ qua hàng đầu.
  - Không có tên môn nhưng có cột bên trái Thứ 2 → **dạng lưới**: cột trái là số tiết 1–10 (dừng khi gặp chữ dài > 3 ký tự),
    mỗi ô môn phủ các tiết theo chiều cao. Ô môn: bỏ mã học phần đầu (≥ 4 ký tự in hoa có chữ số, ví dụ "INS330 - 1"),
    phần từ chữ "Phòng" trở đi là phòng ("Phòng: G8.104" → "G8.104").
  - Chọn kết quả có nhiều sự kiện nhất. Không có hàng tiêu đề nào cho kết quả → thử **danh sách thường**: hàng tiêu đề có cột
    "Thứ"/"Ngày", "Bắt đầu"/"Từ", "Kết thúc"/"Đến", "Đầu việc"/"Môn"/"Tên"/"Sự kiện"…, tuỳ chọn "Ghi chú"/"Phòng".
    Mỗi dòng: thiếu tên → `unreadable`; thiếu thứ/giờ → `no_time`; không hiểu → `unreadable`. Dạng này **không** cần rà soát
    (`needs_review = 0`) vì có giờ thật.
- **BR-TKB-25 Theo nguồn** ([`sources.rs`](../../../crates/core/src/import/sources.rs)):
  - CSV: dấu phân cách là ký tự xuất hiện nhiều nhất trong 5 dòng đầu trong `,` `;` tab; số cột mỗi dòng tự do.
  - XLSX: đọc mọi sheet, ô gộp được tính là một ô lớn, ô giờ kiểu Excel đổi sang HH:MM; giữ sheet cho nhiều sự kiện nhất.
  - ICS: mỗi `VEVENT` có `SUMMARY`, `DTSTART` có giờ (sự kiện cả ngày → `no_time`), `DTEND` hoặc `DURATION`;
    giờ UTC (`…Z`) đổi theo múi giờ máy; sự kiện dài từ 24 giờ → `unreadable`; `RRULE … BYDAY=` sinh một sự kiện cho mỗi thứ
    (giờ UTC đổi sang ngày khác thì thứ cũng dời theo);
    `LOCATION` là phòng; không cần rà soát.
  - PDF: xem BR-TKB-26.
- **BR-TKB-26 PDF.** Đọc bằng pdfium đi kèm app ([`PdfiumReader`](../../../crates/app/src/reading.rs), `<resource_dir>/resources/reading/pdfium.dll`, nạp lần đầu cần dùng),
  tối đa 20 trang, render ×2 thang xám. Ô bảng tìm bằng đường kẻ: vạch ngang ≥ 30 px, vạch dọc ≥ 7 px và phải chạm vạch ngang,
  độ tương phản > 18; ô hợp lệ ≥ 12×12 px, không chạm mép, lấp ≥ 80 %
  ([`find_cells`](../../../crates/core/src/import/cells.rs)). Chữ trong ô lấy từ lớp text của PDF; các trang nối dọc.
  PDF không có lớp chữ (ảnh scan) → lỗi `scanned_pdf`, gợi ý dùng AI.
- **BR-TKB-27 Gọn kết quả.** Bản nháp trùng (môn không phân biệt hoa thường, thứ, giờ bắt đầu, giờ kết thúc) chỉ giữ một,
  bản sau vào `skipped` với lý do `duplicate` (`row = 0`). Sắp theo thứ rồi giờ. Dòng bị bỏ có `row` (số thứ tự dòng/môn)
  và `text` (≤ 300 ký tự, một dòng).
- **BR-TKB-28 (gốc UC-08 E1) Không đọc được gì** → lỗi, **không tạo lịch nào**.

## Trạng thái & lỗi

| Mã / reason | Thông điệp |
|---|---|
| `IO` / `import_read_failed` | "Không đọc được file này" (không tồn tại, không phải file) |
| `UNSUPPORTED` / `file_too_large` | "File lớn hơn 20 MB" (kéo thả: "File lớn hơn 20 MB, app không đọc được") |
| `UNSUPPORTED` / `unsupported_type` | "Chỉ nhận file .xlsx, .csv, .ics, .pdf, .png, .jpg" |
| `UNSUPPORTED` / `file_damaged` | "File bị hỏng hoặc không đúng định dạng" |
| `UNSUPPORTED` / `image_needs_ai` | "Ảnh lịch được đọc bằng AI: hãy dùng nút Nhập từ ảnh (AI)" |
| `UNSUPPORTED` / `scanned_pdf` | "File này là ảnh scan, hãy dùng Nhập từ ảnh (AI)" |
| `UNSUPPORTED` / `pdf_damaged` | "File PDF bị hỏng hoặc có mật khẩu" / "Không đọc được file PDF này" |
| `UNSUPPORTED` / `reading_library_missing` | "Không mở được bộ đọc PDF đi kèm app. Hãy cài lại app rồi thử lại." |
| `VALIDATION` / `no_timetable_found` | "Không đọc được lịch trong file này" |
| `VALIDATION` / `no_bytes`; `IO` / `stash_failed` | "Không nhận được file"; "Không lưu tạm được file: …" (kéo thả) |

Lý do bỏ dòng (`SkipReason`): `unreadable` → "không đọc được", `no_time` → "không có thứ hoặc tiết", `duplicate` → "trùng dòng khác".

## Dữ liệu

Ghi `timetable` (1 dòng), `category` (tạo khi chưa có), `event` (`source = 'import'`, `roadmap_item_id = NULL`,
`needs_review` theo nguồn). File kéo thả nằm lại ở `app_cache_dir/dropped.*` (ghi đè lần sau). Không bảng nào khác.

## Commands

- `timetable.import {source: string}` → `TimetableImportResponse {timetable, events, skipped}`.
- `stash_dropped_file` (raw bytes, header `file-name`) → đường dẫn tạm; chỉ dùng cho kéo thả.
- Ảnh: `timetable.importAi`, `timetable.importAgent` dùng chung bước lưu ([`save_import`](../../../crates/core/src/import/mod.rs)) —
  xem [ai-reading.md](ai-reading.md).

## Giao diện

`nhap-file`, vùng thả `aria-label="Thả file lịch vào đây"` (chữ ".xlsx · .csv · .ics · .pdf"), `nut-chon-file`.
Thẻ chỉ có trên desktop (ẩn khi `platform = android`).

## Kiểm thử

- [`import.rs`](../../../crates/core/tests/import.rs): `ac_30_import_ics_xlsx_csv` (kết quả từng fixture, lý do bỏ, đầu việc dùng lại),
  `p_06_import_size_and_type` (20 MB, đuôi giả, `.exe`, file không có lịch, đường dẫn không tồn tại → không tạo lịch).
- [`import_files.rs`](../../../crates/app/tests/import_files.rs): `ac_28_import_school_layouts_offline` (grid.pdf, list.pdf qua pdfium thật,
  8 sự kiện, tất cả `needs_review`), `ac_28_pictures_offline_point_to_ai_import`, `ac_29_no_table_creates_nothing`.
- [`contracts.rs`](../../../crates/app/tests/contracts.rs): `contract_timetable_import` (`.html` → `UNSUPPORTED`).
- Unit trong [`layout.rs`](../../../crates/core/src/import/layout.rs) và [`cells.rs`](../../../crates/core/src/import/cells.rs).
- Fixture: [`crates/core/tests/fixtures/`](../../../crates/core/tests/fixtures/) — `grid.*` (dạng lưới), `list.*` (dạng danh sách),
  `plain.csv` (danh sách thường), `week.ics`; `*.html` là bản gốc để in ra PDF/ảnh, không nhập được.
- App thật: [verify timetable-import](../../../.claude/skills/verify-self-manager/features/timetable-import.md) (`tkb-drop-file`, `tkb-review`).

## Ghi chú

- Phát hiện bố cục dựa trên toạ độ ô nên XLSX/CSV dùng chỉ số hàng/cột, PDF dùng pixel; cùng một bộ luật cho cả hai.
- Lệch spec gốc:
  - UC-08 cho phép thả ảnh vào cùng ô nhập file và nói "OCR chạy trên máy"; code không có OCR — ảnh và PDF scan phải đi qua AI (cần mạng).
  - ICS và "danh sách thường" cho giờ thật nên không đánh dấu rà soát; spec gốc chỉ nói về nguồn có tiết.
