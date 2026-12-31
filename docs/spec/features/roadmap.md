---
summary: Lộ trình dài hạn — việc không có hạn chót được tự xếp N buổi/tuần vào khoảng trống của thời khoá biểu đang dùng, nhường chỗ cho sự kiện cố định, kèm quỹ giờ trong tuần.
code: [crates/core/src/roadmap/mod.rs, crates/core/src/timetable/mod.rs, crates/core/src/service.rs, crates/core/src/sync/merge.rs, crates/app/src/commands.rs, ui/src/pages/RoadmapPage.svelte, ui/src/pages/TimetablePage.svelte, ui/src/mobile/CalendarScreen.svelte, ui/src/mobile/MoreScreen.svelte]
tables: [roadmap_item, event, category, timetable, setting]
related: [timetable.md, goals.md, settings.md, sync-pairing.md, ../data-model.md, ../commands.md]
---
# Lộ trình dài hạn

## Mục đích

Cho những việc "không có quái vật Deadline" (học Docker, luyện tiếng Anh…): người dùng đặt mức ưu tiên
(= số buổi mỗi tuần) và thời lượng mỗi buổi, app tự chọn ngẫu nhiên ô trống trong thời khoá biểu (TKB)
đang dùng và tạo sự kiện 🧭 (`event.source = 'roadmap'`). Lịch cố định luôn được ưu tiên: sự kiện thật
đè lên buổi 🧭 thì buổi 🧭 bị dời đi.

## Hành vi

**Thêm việc dài hạn.**
1. "+ Thêm việc dài hạn" `[data-id=nut-them-lo-trinh]` (hoặc "→ Lộ trình" từ mục tiêu tuần, tên điền sẵn).
2. Dialog `[data-id=o-them-lo-trinh]` "Thêm việc dài hạn": "Tên việc" `lt-o-ten` (placeholder "Ví dụ: Học
   Docker cho DevOps"); "Mức ưu tiên" `lt-o-uu-tien` gồm `lt-ut-1` "Ít quan trọng · 1 buổi/tuần", `lt-ut-2`
   "Quan trọng · 2 buổi/tuần" (mặc định), `lt-ut-3` "Rất quan trọng · 3 buổi/tuần"; "Thời lượng mỗi buổi
   (phút)" `lt-o-thoi-luong` (mặc định 120, min 30, max 240, step 15). Ghi chú: "App chọn ngẫu nhiên ô trống
   trong thời khóa biểu. Xếp xong bạn vẫn đổi giờ được ở bước Chỉnh sửa."
3. "🧭 Xếp lịch" `[data-id=lt-o-xep-lich]` → `roadmap_save`. Lỗi hiện trong dialog. Thành công → đóng dialog,
   toast theo kết quả xếp:
   - xếp đủ: "Đã thêm: Thứ 3 13:00–15:00, Thứ 6 18:30–20:30";
   - xếp một phần: "Đã thêm: <các buổi>. Còn thiếu N buổi vì lịch đã full" (hiện 4 giây);
   - không xếp được buổi nào: "Lịch của bạn đã full";
   - không xếp mới và không thiếu: "Đã cập nhật lộ trình".

**Thẻ việc** (`[data-id=danh-sach-lo-trinh]`, mỗi thẻ `data-id` = id): ô vuông màu đầu việc chứa 2 ký tự đầu
tên, tên, nút ✎, vạch ưu tiên + nhãn ("Ít quan trọng" / "Quan trọng" / "Rất quan trọng"), "<p> buổi/tuần ·
<m> phút/buổi", các buổi đã xếp "🧭 Thứ 2 · 07:00–09:00". Thiếu buổi → chip đỏ "Thiếu N buổi" và nút
"Xếp lại" (`roadmap_place`, toast như trên). Rỗng: "Chưa có việc dài hạn nào. Bấm “+ Thêm việc dài hạn” để
bắt đầu." Sắp theo ưu tiên giảm dần, rồi cũ trước.

**Sửa / xoá.** ✎ → dialog "Sửa việc dài hạn" (cùng nút "🧭 Xếp lịch"), có thêm "Xóa" → xác nhận "Xóa việc
dài hạn": "Xóa “<tên>” và các buổi 🧭 của việc này trên mọi thời khóa biểu?" → toast "Đã xóa việc dài hạn".

**Quỹ giờ trong tuần** `[data-id=quy-gio-trong]`: "Tính trên buổi Sáng, Chiều, Tối." (thêm ", Khuya" khi bật),
thanh tỉ lệ và ba dòng "Lịch cố định", "Lộ trình đã xếp", "Còn trống" dạng "<h>g <m>p". Có việc thiếu buổi →
hộp `[data-id=vi-du-full]` "⚠ Lịch của bạn đã full, một số buổi chưa xếp được.". Nút "Bật Buổi khuya trong Cài
đặt →" `[data-id=nut-mo-rong-gio]` (luôn hiện) chuyển sang Cài đặt. Bảng chú thích mức ưu tiên ở cuối.

**Trong Thời khoá biểu** (chi tiết ở [timetable.md](timetable.md)):
- Lưới tuần vẽ buổi 🧭 viền đứt, nhãn "🧭 <đầu việc>", phụ đề "tự xếp"; bước sửa cũng ghi "tự xếp";
  trên điện thoại có "Ô viền đứt là app tự xếp từ Lộ trình." và "🧭 Buổi này do app tự xếp từ Lộ trình."
- Lưu sự kiện thủ công đè lên buổi 🧭 → lưu thành công, buổi 🧭 bị xoá và xếp lại; toast
  "Đã dời lịch Lộ trình: <tên> → Thứ x hh:mm–hh:mm; <tên> thiếu N buổi" (4 giây).
- "Xong" (kích hoạt TKB) → xếp các buổi còn thiếu; toast "Đã kích hoạt lịch · Lộ trình xếp X buổi, thiếu Y buổi"
  khi còn thiếu, ngược lại "Đã lưu và áp dụng thời khóa biểu".

## Quy tắc

- **BR-RM-01 (gốc BR-12) Số buổi.** Cần `priority` buổi/tuần (1, 2, 3). Thiếu = `priority` − số sự kiện 🧭 của
  việc trong **TKB đang dùng** (không âm). Đủ rồi thì không làm gì, buổi cũ không bị dời.
- **BR-RM-02 (gốc BR-12) Chọn ô.** Với mỗi buổi thiếu: ứng viên là mọi giờ bắt đầu trên lưới 15 phút tính từ
  đầu mỗi buổi đang bật (Sáng 07:00–11:35, Chiều 13:00–17:30, Tối 18:30–21:00, Khuya 21:11–06:00 hôm sau nếu
  bật), sao cho cả buổi nằm gọn trong buổi đó và không chạm bất kỳ sự kiện nào, kể cả sự kiện kéo qua đêm từ hôm trước (chạm mép được).
  Ưu tiên ứng viên ở các thứ chưa có buổi của việc này; nếu không có thì lấy mọi ứng viên. Chọn **ngẫu nhiên
  đều** trong nhóm. Không cắt ngắn, không chia buổi. Hết ứng viên thì dừng, báo `missing`.
- **BR-RM-03 Nhiều việc.** Khi kích hoạt TKB: xếp lần lượt theo ưu tiên giảm dần, rồi `created_at` tăng dần.
  Kết quả chỉ liệt kê việc có xếp mới hoặc còn thiếu.
- **BR-RM-04 Đầu việc.** Việc mới dùng đầu việc (category) trùng tên (không phân biệt hoa thường); không có thì
  tạo đầu việc mới tên = 100 ký tự đầu của tên việc, màu 1–9 đang ít dùng nhất (hoà thì số nhỏ hơn). Đổi tên
  việc về sau không đổi đầu việc.
- **BR-RM-05 Sửa.** Chỉ đổi tên → không xếp lại. Đổi `priority` hoặc `session_minutes` → xoá mọi buổi 🧭 của
  việc trong TKB đang dùng rồi xếp lại từ đầu.
- **BR-RM-06 Không có TKB đang dùng.** `roadmap_save` tự tạo một TKB rỗng tên "Lịch tạo ngày dd/MM/yyyy" và
  kích hoạt nó (cũng vậy nếu TKB đang dùng đã bị xoá). `roadmap_place` thì báo lỗi.
- **BR-RM-07 (gốc BR-13) Nhường lịch cố định.** Khi lưu một sự kiện không phải 🧭 (mới, thủ công, hoặc sự kiện
  nhập từ file vừa sửa — sẽ thành thủ công) đè lên buổi 🧭 cùng thứ: các buổi 🧭 đó bị xoá mềm, sự kiện được
  lưu, rồi mỗi việc bị ảnh hưởng được xếp lại theo BR-RM-02; kết quả trả trong `moved`. Đè lên sự kiện không
  phải 🧭 → lỗi `event_overlap`.
- **BR-RM-08 Sửa tay buổi 🧭.** Buổi 🧭 sửa giờ vẫn giữ `source = roadmap` và không được đè lên bất kỳ sự kiện
  nào (kể cả 🧭 khác). Xoá tay một buổi 🧭 không tự xếp lại; việc hiện "Thiếu 1 buổi" tới lần "Xếp lại",
  lần sửa ưu tiên/thời lượng, hoặc lần kích hoạt TKB kế tiếp.
- **BR-RM-09 Xoá việc.** Xoá mềm việc và mọi buổi 🧭 của nó trên **mọi** TKB.
- **BR-RM-10 (gốc BR-16) Quỹ giờ.** Tổng = tổng độ dài các buổi đang bật × 7: Sáng 275 + Chiều 270 + Tối 150 =
  695 phút/ngày → 4865 phút (81g 5p); bật Khuya thêm 529 phút/ngày. "Lịch cố định" = phần nằm trong các buổi đang bật của sự kiện không
  phải 🧭 trong TKB đang dùng, "Lộ trình đã xếp" = tính tương tự cho sự kiện 🧭, "Còn trống" = max(0, tổng − hai số trên).
  Ví dụ một ngày làm 05:00–22:00 tính 695 phút cố định khi Khuya tắt. Ví dụ khác: 19g50p cố định + 12g lộ trình → 49g15p trống.
- **BR-RM-11 Giới hạn.** Tên 1–200 ký tự; ưu tiên 1–3; thời lượng 30–240 phút và chia hết cho 15.
- **BR-RM-12 Sau merge.** Buổi 🧭 của việc đã xoá (hoặc của TKB đã xoá) bị xoá; nếu một việc có nhiều buổi hơn
  `priority` trong một TKB (hai máy cùng xếp), giữ các buổi cũ nhất, xoá phần dư
  ([merge.rs](../../../crates/core/src/sync/merge.rs)).

## Trạng thái & lỗi

Mỗi buổi 🧭 là một `event` bình thường; việc chỉ có trạng thái "đủ buổi" / "thiếu N buổi" (tính ra).

| Reason | Code | Thông báo |
|---|---|---|
| `invalid_priority` | VALIDATION | "Mức ưu tiên phải từ 1 đến 3" |
| `invalid_session_minutes` | VALIDATION | "Thời lượng mỗi buổi phải từ 30 đến 240 phút và chia hết cho 15" |
| `roadmap_item_not_found` | NOT_FOUND | "Không tìm thấy việc dài hạn này" |
| `no_active_timetable` | CONFLICT | "Chưa có thời khóa biểu đang dùng để xếp lịch" |
| `event_overlap` (từ `event_save`) | CONFLICT | "Trùng giờ với <đầu việc> hh:mm–hh:mm" |
| `empty_text` / `text_too_long` | VALIDATION | "Nội dung không được để trống" / "Nội dung không được vượt quá 200 ký tự" |

## Dữ liệu

- `roadmap_item` (đồng bộ): `title`, `priority`, `session_minutes`, `category_id`, cùng cột chung.
- `event` (đồng bộ): buổi 🧭 có `source = 'roadmap'`, `roadmap_item_id`, `timetable_id`, `category_id`,
  `weekday` (1 = Thứ 2 … 7 = Chủ Nhật), `start_min`, `end_min` (phút từ 00:00; `end_min` > 1440 khi qua đêm),
  `note = NULL`, `needs_review = 0`.
- Đọc `setting.night_enabled` và id TKB đang dùng. DTO: `RoadmapItem { …, slots: Slot[], missing }`,
  `Slot { event_id, weekday, start, end }`, `Placement { roadmap_item_id, title, placed, missing }`,
  `TimeFigures { total_min, fixed_min, roadmap_min, free_min }`.

## Commands

| Command | Input | Trả về |
|---|---|---|
| `roadmap_list` | — | `{ items: RoadmapItem[], figures: TimeFigures }` |
| `roadmap_save` | `{ id?, title, priority, session_minutes }` | `{ item, placement }` |
| `roadmap_place` | `{ id }` | `Placement` |
| `roadmap_delete` | `{ id }` | `{}` |
| `timetable_activate` | `{ id }` | `{ timetable, placements: Placement[] }` |
| `event_save` | `EventSaveInput` | `{ event, moved: Placement[] }` |

Event: `data_changed ["roadmap","timetable"]`; `settings_update` cũng phát `"roadmap"` (bật/tắt Khuya đổi quỹ giờ).

## Giao diện

- Desktop: [RoadmapPage.svelte](../../../ui/src/pages/RoadmapPage.svelte) `[data-id=trang-lo-trinh]`, menu
  `[data-id=menu-lo-trinh]` "Lộ trình dài hạn". Esc đóng dialog.
- Điện thoại: tab "Thêm" → "Lộ trình dài hạn" (`di-lo-trinh`), trang nhúng trong `khung-lo-trinh`; thẻ ở màn Thêm
  tóm tắt "<n> việc · <k> buổi đã xếp tuần này" ([MoreScreen.svelte](../../../ui/src/mobile/MoreScreen.svelte)).
  Lịch tuần điện thoại: [CalendarScreen.svelte](../../../ui/src/mobile/CalendarScreen.svelte).

## Kiểm thử

- Rust [core_rules.rs](../../../crates/core/tests/core_rules.rs): `ac_32_33_34_36_38_roadmap_and_figures`
  (3 buổi ở 3 thứ khác nhau, nhường sự kiện thủ công, quỹ giờ 1190/720/2955 phút), `ac_33_and_34_partial_and_full`,
  `p_07_placement_invariants` (proptest: không đè sự kiện cố định, không sự kiện nào lỗi).
- Chưa có test UI và chưa có file verify riêng cho trang này.

## Ghi chú

- Ngẫu nhiên đều theo **ứng viên**, nên thứ nào còn nhiều khoảng trống thì dễ được chọn hơn.
- Đổi ưu tiên/thời lượng chỉ xếp lại trong TKB đang dùng; TKB khác giữ buổi cũ. Nếu giảm ưu tiên, TKB khác có
  thể dư buổi cho tới khi merge sync dọn (BR-RM-12) — lúc chỉ dùng một máy thì không có gì dọn.
- Chỉ đổi tên mà việc đang thiếu buổi thì toast vẫn là "Lịch của bạn đã full".

**Lệch spec gốc** (`WebNOcode_ideas.md`):
- UC-12 E3: gốc nói "tạo TKB rỗng rồi kích hoạt" khi chưa có TKB đang dùng; code làm vậy cho `roadmap_save`
  nhưng "Xếp lại" (`roadmap_place`) thì báo lỗi `no_active_timetable`.
- BR-16: gốc chỉ nói tổng giờ của các buổi đang bật; code còn chặn "Còn trống" không âm (`max(0, …)`).
