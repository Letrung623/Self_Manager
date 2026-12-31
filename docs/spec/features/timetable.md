---
summary: Thời khoá biểu (TKB) lặp lại mỗi tuần — nhiều lịch, một lịch đang dùng, sự kiện vào giờ bất kỳ, đầu việc có màu, rà soát rồi kích hoạt, xem lưới tuần.
code: [crates/core/src/timetable/mod.rs, crates/core/src/import/mod.rs, crates/core/src/roadmap/mod.rs, crates/core/src/util.rs, ui/src/pages/TimetablePage.svelte, ui/src/mobile/CalendarScreen.svelte]
tables: [timetable, event, category, setting]
related: [timetable-import.md, ai-reading.md, roadmap.md, settings.md, sync-pairing.md, ../data-model.md, ../commands.md]
---
# Thời khoá biểu

## Mục đích

Giữ lịch cố định hằng tuần (lịch học, lịch làm) để người dùng nhìn tuần của mình và để
[Lộ trình](roadmap.md) biết chỗ trống mà tự xếp việc dài hạn. Lịch được đưa vào bằng file,
ảnh (AI) hoặc gõ tay; phần nhập file nằm ở [timetable-import.md](timetable-import.md), phần đọc
ảnh ở [ai-reading.md](ai-reading.md).

## Hành vi

Desktop có 3 bước trong một trang ([`TimetablePage`](../../../ui/src/pages/TimetablePage.svelte)):
`import` (1 · Nhập dữ liệu) → `edit` (2 · Rà soát & chỉnh sửa) → `view` (3 · Xem lịch).

**Mở trang.** Lần đầu vào trang luôn thử bước `view`; không có lịch đang dùng thì về `import`.
Sự kiện `data_changed` / `day_changed` tải lại nhưng giữ bước hiện tại (lịch đang sửa bị xoá thì về `view`).

**Bước 1 — Nhập thời khoá biểu** (`trang-tkb-nhap`). Ba thẻ:
1. "Tải file lịch" (`nhap-file`, ẩn trên điện thoại): kéo thả hoặc "Chọn file" → [timetable-import.md](timetable-import.md).
2. "Nhập từ ảnh (AI)" (`nhap-anh`): chỉ bật khi đã có khoá API dùng được trên máy này hoặc đã chọn AI cài sẵn → [ai-reading.md](ai-reading.md).
   Chưa sẵn sàng thì hiện lý do và nút "Mở Cài đặt" (`nut-cai-dat-ai`).
3. "Tự nhập tay" (`nut-tu-nhap-tay`): gọi `timetable.create` không tên → lịch rỗng tên
   "Lịch tạo ngày dd/mm/yyyy" → sang bước 2.

Có lịch rồi thì thêm nút "Các lịch đã tạo (n)" và "← Về lịch đang dùng".
Nhập xong (file/ảnh) luôn tạo **lịch mới, chưa kích hoạt**; lịch đang dùng giữ nguyên cho tới khi bấm "Xong".

**Bước 2 — Rà soát & chỉnh sửa** (`trang-tkb-sua`).
1. Mỗi thứ một thẻ (`bang-su-kien` › `the-ngay-1..7`), ba thẻ một hàng, điện thoại một cột. Mỗi sự kiện một dòng: vạch màu,
   tên đầu việc, "hh:mm–hh:mm · ghi chú"; ngày không có gì ghi "Trống". Sự kiện chưa có thứ nằm ở thẻ "Chưa rõ thứ"
   (`the-ngay-chua-ro`) đứng đầu. Dòng có `needs_review` hoặc có lỗi được tô vàng; chip vàng "kiểm tra lại giờ"; chip đỏ
   theo lỗi: "Thiếu thông tin", "Trùng giờ", "Dưới 15 phút". Sự kiện Lộ trình có 🧭 và ghi chú "tự xếp".
2. Nếu lần nhập có dòng bị bỏ: hộp vàng "Một số dòng trong file chưa xếp được tự động (n):" liệt kê
   "Dòng {row}: {text} ({lý do})" với lý do "không có thứ hoặc tiết" / "trùng dòng khác" / "không đọc được";
   dòng không rõ số (`row = 0`) thì bỏ phần "Dòng {row}:". Hộp mất khi mở lịch khác.
3. ＋ trên thẻ (`them-ngay-1..7`) mở hộp `o-su-kien`: Đầu việc, Thứ, "Bắt đầu", "Kết thúc" (mỗi ô là hai danh sách giờ 00–23 và phút, không bao giờ có AM/PM; qua đêm thì hiện "Xong lúc hh:mm ngày hôm sau."),
   "Ghi chú (phòng, link…)". Mặc định thứ của thẻ, 07:00–09:30. Chưa có đầu việc nào thì toast
   "Hãy thêm một đầu việc trước" và mở hộp thêm đầu việc. Lỗi hiện ngay trong hộp, hộp không đóng.
4. Bấm một sự kiện để sửa trong cùng hộp đó; hộp có thêm "Xóa" (`sk-o-xoa`, hỏi "Xóa sự kiện “…” (Thứ x hh:mm–hh:mm)?" →
   toast "Đã xóa sự kiện").
5. Hàng "Đầu việc" phía trên (`danh-muc-dau-viec`): bấm một tên mở `o-danh-muc` để đổi tên/màu hoặc "Xóa";
   "＋ Đầu việc mới" (`nut-them-dau-viec`) mở cùng hộp, chọn sẵn màu ít dùng nhất, Enter cũng lưu.
6. "Xong → Xem lịch" (`nut-xong-xem-lich`) chỉ bật khi `can_activate` (không sự kiện nào có lỗi; `needs_review` không tính là lỗi).
   Bấm → `timetable.activate` → toast "Đã lưu và áp dụng thời khóa biểu", hoặc
   "Đã kích hoạt lịch · Lộ trình xếp x buổi, thiếu y buổi" khi Lộ trình còn thiếu → sang bước 3.
7. "⟲ Nhập lại lịch" (`nut-nhap-lai-lich`) mở hộp "Các lịch đã tạo".

Mọi thay đổi sự kiện/đầu việc lưu ngay vào DB (kể cả khi đang sửa lịch đang dùng); "Xong" chỉ kích hoạt.

**Hộp "Các lịch đã tạo"** (`o-cac-lich-da-tao`): mới nhất trước; mỗi dòng: tên, chip "Đang dùng",
ngày giờ tạo, "n sự kiện"; nút "Mở lại", "Đổi tên" (sửa tại chỗ, Enter/Lưu), "Xóa" (tắt với lịch đang dùng;
hỏi "Bạn chắc chắn muốn xóa “…”?"). "+ Tạo lịch mới" về bước 1. "Mở lại" gọi `timetable.activate` rồi mở bước 2;
nếu kích hoạt bị từ chối (lịch còn lỗi) thì **im lặng** mở bước 2 mà không kích hoạt.
Tải lịch thất bại thì tự tải lại một lần; vẫn lỗi thì hiện toast lý do và giữ màn hình đang mở.
Bước 2 luôn là lịch được mở sau cùng; lần tải cũ về muộn thì bỏ.

**Bước 3 — Thời khóa biểu tuần** (`trang-tkb-xem`). Một hàng tên đầu việc kèm màu (`loc-dau-viec`), chỉ những đầu việc có
sự kiện trong lịch. Bấm một tên (`loc-{id}`) → mọi sự kiện của đầu việc đó nổi lên, phần còn lại mờ đi; bấm lại để bỏ.
Hàng luôn nằm trên một dòng: tên dài bị cắt "…" (rê chuột thấy đủ), không đủ chỗ thì cuộn ngang.
Lưới (`luoi-lich-tuan`): cột Giờ, "Thứ 2 · dd/mm" … "Chủ Nhật · dd/mm" của tuần hiện tại, cột hôm nay tô nổi.
Trục giờ liền mạch 07:00–17:00, tự nới theo giờ tròn cho đủ mọi sự kiện, kể cả sau nửa đêm (sự kiện qua đêm vẽ liền
trong cột của ngày bắt đầu). 48 px/giờ, khối cao tối thiểu 22 px, màu theo đầu việc, Lộ trình viền đứt + "· tự xếp".
"✎ Chỉnh sửa thời khóa biểu" (`nut-chinh-sua-tkb`) mở bước 2 với lịch đang dùng.

**Điện thoại** ([`CalendarScreen`](../../../ui/src/mobile/CalendarScreen.svelte), tab "Lịch", `trang-lich`):
- Chưa có lịch đang dùng: "Chưa có thời khóa biểu đang dùng." + nút "📥 Nhập thời khóa biểu" (`nut-nhap-tkb`).
- Có lịch: hai tab "Xem lịch" (`che-do-xem`) / "Rà soát & sửa" (`che-do-sua`).
  "Xem lịch": dải 7 ngày T2…CN (`ngay-1`…`ngay-7`, mặc định hôm nay), sự kiện chia vào Sáng (trước 12:00), Chiều (trước 18:00), Tối theo giờ bắt đầu; ô trống ghi "Trống", hoặc "{đầu việc} đến hh:mm" khi việc của buổi trước còn kéo dài.
  Chạm sự kiện mở bottom sheet sửa. "Rà soát & sửa": "＋ Thêm sự kiện", danh sách nhóm theo thứ.
- Bottom sheet `sheet-su-kien` ("Thêm sự kiện"/"Sửa sự kiện"): chọn đầu việc dạng chip, thêm đầu việc mới tại chỗ
  (màu = số đầu việc hiện có mod 9 + 1), Thứ T2…CN, Bắt đầu/Kết thúc (mặc định 07:00–09:00, thứ = ngày đang xem),
  Ghi chú. Lưu → toast "Đã lưu sự kiện". Sửa thì có "Xóa".
- "📥 Nhập lịch mới / các lịch đã tạo" (`nut-quan-ly-tkb`) nhúng nguyên trang desktop (`trang-lich-quan-ly`, nút "← Lịch");
  thẻ "Tải file lịch" bị ẩn nên điện thoại chỉ nhập bằng ảnh hoặc tay.

**Thay đổi do app AI (MCP, chỉ Windows).** App AI sửa TKB được (tạo/đổi tên/kích hoạt/xoá lịch, lưu/xoá sự kiện và đầu việc).
Mỗi thay đổi hiện một toast 🤖, không có nút hoàn lại. App AI cũng có thể nhờ mở "Nhập từ file": trang hỏi trước rồi mới mở hộp chọn file. Xem [mcp.md](mcp.md) BR-MCP-06, BR-MCP-07.

## Quy tắc

- **BR-TKB-01 Giờ theo ngày dương lịch.** Sự kiện đặt được vào bất kỳ giờ nào trong ngày. Giờ lưu bằng phút tính từ 00:00
  của thứ đã chọn; giờ kết thúc nhỏ hơn giờ bắt đầu nghĩa là xong vào ngày hôm sau (cộng 1440,
  [`event_end_min`](../../../crates/core/src/util.rs)). Ví dụ: 05:00–22:00 = 300–1320; 23:00–02:00 = 1380–1560.
  Bản ≤ 0.6.6 lưu giờ trước 07:00 là đêm của thứ trước (`start_min` ≥ 1440); khi đọc, `fetch_events_for_timetable`
  đổi về đúng ngày (Thứ 2 26:00 → Thứ 3 02:00), không ghi lại vào DB.
- **BR-TKB-02 (gốc BR-10) Sự kiện hợp lệ.** Có đủ thứ (1–7, 1 = Thứ 2), giờ, đầu việc; dài ≥ 15 phút.
  Ghi chú ≤ 200 ký tự, trống = không có ([`save_event`](../../../crates/core/src/timetable/mod.rs)).
  Bốn buổi (Sáng 07:00–11:35, Chiều 13:00–17:30, Tối 18:30–21:00, Khuya 21:11–06:00) chỉ còn là giờ Lộ trình được phép
  tự xếp và cách tính quỹ giờ, xem [roadmap.md](roadmap.md).
- **BR-TKB-03 (gốc BR-10) Không trùng giờ.** Hai sự kiện cùng lịch không được giao nhau, kể cả khi một sự kiện kéo qua ngày sau (đêm Chủ Nhật gặp sáng Thứ 2); chạm mép
  (end = start) được. Lỗi lấy sự kiện trùng đầu tiên: "Trùng giờ với {tên đầu việc} {hh:mm}–{hh:mm}",
  `conflicts` chứa id mọi sự kiện trùng.
- **BR-TKB-04 (gốc BR-13) Lộ trình nhường lịch cố định.** Lưu sự kiện không phải 🧭 mà đè lên sự kiện 🧭:
  các sự kiện 🧭 đó bị xoá mềm, việc Lộ trình tương ứng được xếp lại ngay
  ([`place_item_in_timetable`](../../../crates/core/src/roadmap/mod.rs)); kết quả trả về trong `moved`, UI toast
  "Đã dời lịch Lộ trình: {việc} → Thứ x hh:mm–hh:mm; {việc} thiếu n buổi". Sửa tay một sự kiện 🧭 thì nó vẫn là
  `roadmap` và không được đè lên bất kỳ sự kiện nào (kể cả 🧭 khác).
- **BR-TKB-05 Sửa là xác nhận.** Sự kiện chỉ sửa được trong đúng lịch chứa nó; gửi mã lịch khác thì báo `event_not_found`, không đổi gì. Lưu một sự kiện bất kỳ đặt `needs_review = 0`; sự kiện `import` được sửa chuyển thành `manual`.
- **BR-TKB-06 Kích hoạt.** Chỉ kích hoạt khi mọi sự kiện không có lỗi (`incomplete`, `too_short`, `overlap`).
  Kích hoạt: xoá `needs_review` của mọi sự kiện, ghi `setting.active_timetable_id`, rồi xếp phần Lộ trình còn
  thiếu vào lịch này (gốc BR-12, xem [roadmap.md](roadmap.md)). Lỗi được tính lại mỗi lần đọc, không lưu.
- **BR-TKB-07 (gốc UC-10) Nhiều lịch.** Tên 1–100 ký tự (cắt khoảng trắng, NFC); tên mặc định "Lịch tạo ngày dd/mm/yyyy".
  Danh sách mới nhất trước. Không xoá được lịch đang dùng. Xoá lịch = xoá mềm lịch và mọi sự kiện của nó. Lịch cũ giữ nguyên để mở lại.
- **BR-TKB-08 Đầu việc.** Tên 1–100 ký tự, không trùng (không phân biệt hoa thường) với đầu việc còn sống;
  màu là số 1–9 (CSS `dm-1`…`dm-9`). Đầu việc dùng chung cho mọi lịch và Lộ trình. "Đang dùng" = có sự kiện
  hoặc việc Lộ trình còn sống trỏ tới; đang dùng thì không xoá được. Đầu việc tự tạo (khi nhập file/ảnh, khi Lộ trình)
  lấy màu ít được dùng nhất, hoà thì số nhỏ nhất ([`find_or_create_category_for_item`](../../../crates/core/src/roadmap/mod.rs)).
- **BR-TKB-09 (gốc BR-11) Lưới tuần.** `timetable.week` trả: lịch đang dùng, `week_start` = Thứ 2 tuần này, `today`,
  sự kiện và đầu việc.
- **BR-TKB-10 (gốc BR-16) Số giờ trống.** Tính trên lịch đang dùng và các buổi đang bật
  ([`compute_figures`](../../../crates/core/src/roadmap/mod.rs)); hiển thị và quy tắc chi tiết ở [roadmap.md](roadmap.md).
- **BR-TKB-11 Lịch đang dùng sau đồng bộ.** Nếu đồng bộ làm lịch đang dùng bị xoá, lịch còn sống mới nhất trở thành
  lịch đang dùng (hoặc không còn lịch nào) — xem [sync-pairing.md](sync-pairing.md).

## Trạng thái & lỗi

Trạng thái lịch: chưa kích hoạt ↔ đang dùng (chỉ một lịch). Lỗi sự kiện (`issues`, tính khi đọc):

| Lỗi | Điều kiện | Chip UI |
|---|---|---|
| `incomplete` | thiếu thứ, giờ bắt đầu/kết thúc hoặc đầu việc (thường do AI đọc thiếu) | "Thiếu thông tin" |
| `too_short` | < 15 phút | "Dưới 15 phút" |
| `overlap` | giao với sự kiện khác | "Trùng giờ" |

Lỗi command (`code` / `reason` / thông điệp):

| Command | Mã | Thông điệp |
|---|---|---|
| mọi | `NOT_FOUND` / `timetable_not_found` | "Không tìm thấy thời khóa biểu này" |
| `event.save` | `NOT_FOUND` / `category_not_found`, `event_not_found` | "Không tìm thấy đầu việc này", "Không tìm thấy sự kiện này" |
| `event.save` | `VALIDATION` / `invalid_weekday`, `invalid_start`, `invalid_end` | "Thứ không hợp lệ", "Giờ bắt đầu không hợp lệ", "Giờ kết thúc không hợp lệ" |
| `event.save` | `VALIDATION` / `event_too_short` | "Sự kiện phải kéo dài ít nhất 15 phút" |
| `event.save` | `CONFLICT` / `event_overlap` | "Trùng giờ với {đầu việc} {giờ}" |
| `timetable.activate` | `CONFLICT` / `timetable_has_issues` | "Vẫn còn sự kiện chưa hợp lệ hoặc bị trùng giờ, hãy sửa trước khi xong" |
| `timetable.delete` | `CONFLICT` / `cannot_delete_active_timetable` | "Không thể xóa thời khóa biểu đang dùng" |
| `timetable.week` | `NOT_FOUND` / `no_active_timetable` | "Chưa có thời khóa biểu nào đang dùng" (điện thoại nuốt lỗi này, hiện màn trống) |
| `category.save` | `VALIDATION` / `invalid_color` | "Màu đầu việc không hợp lệ" |
| `category.save` | `CONFLICT` / `duplicate_category_name` | "Đã có đầu việc tên “{tên}” rồi" |
| `category.delete` | `CONFLICT` / `category_in_use` | "Đầu việc này đang được dùng trong lịch, không xóa được" |
| tên | `VALIDATION` / `empty_text`, `text_too_long` | "Nội dung không được để trống", "Nội dung không được vượt quá 100 ký tự" |

## Dữ liệu

- `timetable(name)`; `event(timetable_id, category_id, weekday, start_min, end_min, note, source, roadmap_item_id, needs_review)`;
  `category(name, color)`. Cả ba có cột chung đồng bộ (`versions`, `deleted_at`, …) — xem [../data-model.md](../data-model.md).
  `weekday`/`start_min`/`end_min`/`category_id` có thể NULL (sự kiện từ AI đọc thiếu).
- `source`: `manual` / `import` / `roadmap`. Xoá luôn là xoá mềm.
- `setting` khoá `active_timetable_id` (chuỗi JSON) và `night_enabled`.
- Sự kiện được sắp theo thứ (NULL cuối), giờ bắt đầu, id.

## Commands

`timetable.create {name?}`, `timetable.list`, `timetable.get {id}` (kèm `events`, `can_activate`),
`timetable.rename {id, name}`, `timetable.delete {id}`, `timetable.activate {id}` (kèm `placements`),
`timetable.week`, `event.save {id?, timetable_id, category_id, weekday, start, end, note?}` (kèm `moved`),
`event.delete {id}`, `category.list`, `category.save {id?, name, color}`, `category.delete {id}`.
Hoàn lại thay đổi của app AI: `aiUndo.list`, `aiUndo.restore {id}`, giao diện không gọi — xem [mcp.md](mcp.md).
Nhập: `timetable.import`, `timetable.importAi`, `timetable.importAgent` — xem [timetable-import.md](timetable-import.md),
[ai-reading.md](ai-reading.md). Định nghĩa: [`commands.rs`](../../../crates/app/src/commands.rs), tra cứu ở [../commands.md](../commands.md).
Mọi lệnh ghi phát `data_changed` (`timetable`; thêm `roadmap` với activate/event.save/event.delete).

## Giao diện

| Màn | data-id chính |
|---|---|
| Menu | `menu-thoi-khoa-bieu` |
| Bước 1 | `trang-tkb-nhap`, `buoc-tkb-1`, `lua-chon-nhap`, `nhap-file`, `nut-chon-file`, `nhap-anh`, `nut-chon-anh`, `nhap-anh-ly-do`, `nhap-anh-ai-may`, `nut-cai-dat-ai`, `nhap-tay`, `nut-tu-nhap-tay` |
| Bước 2 | `trang-tkb-sua`, `buoc-tkb-2`, `bang-su-kien`, `the-ngay-1..7`, `the-ngay-chua-ro`, `them-ngay-1..7`, `nut-xong-xem-lich`, `nut-nhap-lai-lich`, `danh-muc-dau-viec`, `nut-them-dau-viec` |
| Hộp | `o-su-kien` (`sk-o-dau-viec`, `sk-o-thu`, `sk-o-bat-dau`, `sk-o-ket-thuc` (mỗi ô có `…-gio`, `…-phut`), `sk-o-qua-dem`, `sk-o-ghi-chu`, `sk-o-luu`, `sk-o-huy`, `sk-o-xoa`), `o-danh-muc` (`dm-o-ten`, `dm-o-mau`, `dm-o-luu`, `dm-o-xoa`), `o-cac-lich-da-tao`, `o-pin-ai` |
| Bước 3 | `trang-tkb-xem`, `loc-dau-viec`, `loc-{id}`, `luoi-lich-tuan`, `cot-1..7`, `nut-chinh-sua-tkb` |
| Điện thoại | `trang-lich`, `lich-trong`, `nut-nhap-tkb`, `che-do-xem`, `che-do-sua`, `dai-ngay`, `ngay-1..7`, `ds-buoi`, `su-kien-{id}`, `ds-su-kien`, `sua-su-kien-{id}`, `nut-quan-ly-tkb`, `trang-lich-quan-ly`, `nut-ve-lich`, `sheet-su-kien` (`k-dm-{id}`, `k-dm-moi`, `k-them-dm`, `k-thu-1..7`, `k-bd`, `k-kt` (`…-gio`, `…-phut`), `k-qua-dem`, `k-gc`, `k-loi`, `k-luu`, `k-xoa`, `k-huy`) |

Escape đóng `o-su-kien`, `o-danh-muc`, `o-cac-lich-da-tao` mà không lưu.

## Kiểm thử

- Rust: [`core_rules.rs`](../../../crates/core/tests/core_rules.rs) — `an_event_may_take_any_hours`, `a_night_stored_by_an_older_version_moves_to_its_calendar_day`,
  `an_event_is_not_saved_under_another_timetable`, `ac_31_timetables_kept_and_reopened`, `ac_32_33_34_36_38_roadmap_and_figures`, `p_07_placement_invariants`;
  [`contracts.rs`](../../../crates/app/tests/contracts.rs) — `contract_timetable_roadmap_goals_settings`.
- UI: [`pages.test.ts`](../../../ui/src/tests/pages.test.ts) — "Timetable";
  [`mobile.test.ts`](../../../ui/src/tests/mobile.test.ts) — "Phone navigation".
- App thật: [verify timetable-import](../../../.claude/skills/verify-self-manager/features/timetable-import.md)
  (`tkb-review`, `tkb-activate`, `tkb-manual`).

## Ghi chú

- Lưu một sự kiện chỉ kiểm tra trùng giờ với sự kiện đã đủ giờ; sự kiện `incomplete` không chặn lưu sự kiện khác.
- "Mở lại" trong "Các lịch đã tạo" nuốt lỗi kích hoạt mà không báo; người dùng chỉ thấy bước 2.
- Lệch spec gốc:
  - UC-11: điện thoại không có lưới 7 cột mà xem từng ngày.
  - UC-08: bước nhập file bị ẩn trên điện thoại (chỉ ảnh/tay).
  - BR-10, UC-11: spec gốc buộc sự kiện nằm trọn trong một buổi và chia lưới theo buổi; giờ sự kiện vào giờ nào cũng được, lưới liền mạch.
  - Spec gốc không có lỗi `incomplete` và trường NULL; code cho phép để chứa hàng AI đọc thiếu.
  - BR-14 nói `needs_review` giữ tới khi "lưu hoặc Xong" — code đúng như vậy, và lưu còn đổi `import` → `manual`.
