---
summary: Cây mục tiêu năm → 3 tháng → tuần, tick "đã đạt" thủ công, tiến độ theo mục tiêu tuần, xoá cả nhánh, đẩy mục tiêu tuần sang Actually Output hoặc Lộ trình.
code: [crates/core/src/goals/mod.rs, crates/core/src/service.rs, crates/app/src/commands.rs, crates/core/src/sync/merge.rs, ui/src/pages/GoalsPage.svelte, ui/src/App.svelte, ui/src/mobile/MobileApp.svelte, ui/src/mobile/MoreScreen.svelte]
tables: [goal, task]
related: [actually-output.md, roadmap.md, sync-pairing.md, ../data-model.md, ../commands.md]
---
# Mục tiêu

## Mục đích

Giữ hướng đi dài hạn: mục tiêu 1 năm chia thành mục tiêu 3 tháng, rồi thành mục tiêu tuần. Mục tiêu tuần
"bấm một cái là thành việc cụ thể" — sang Actually Output hoặc Lộ trình dài hạn. App không tự tick mục tiêu.

## Hành vi

**Xem cây** `[data-id=cay-muc-tieu]`: mỗi mục tiêu năm là một khối `<details>` mở sẵn, trong đó các mục tiêu
3 tháng (cũng mở sẵn), trong đó các mục tiêu tuần. Mỗi dòng: checkbox "đã đạt", nhãn tầng ("1 năm",
"3 tháng", "Tuần"), tên (bấm để sửa). Dòng đã đạt có class `dat`. Mục tiêu 3 tháng có thanh tiến độ
"<n>%" khi có ít nhất một mục tiêu tuần con. Chưa có gì: "Chưa có mục tiêu nào. Bấm “+ Mục tiêu năm” để bắt đầu."

**Thêm.**
1. "+ Mục tiêu năm" `[data-id=nut-them-muc-tieu-nam]`, hoặc nút "＋" trên dòng năm ("Thêm mục tiêu 3 tháng")
   / dòng 3 tháng ("Thêm mục tiêu tuần") — tầng và cha được chọn sẵn.
2. Dialog `[data-id=o-them-muc-tieu]` "Thêm mục tiêu": "Tầng" `mt-o-tang` ("Mục tiêu 1 năm" / "Mục tiêu 3
   tháng" / "Mục tiêu 1 tuần"), "Thuộc mục tiêu" `mt-o-cha` (chỉ khi không phải tầng năm; liệt kê mọi mục
   tiêu ở tầng ngay trên; đổi tầng thì cha tự chọn mục đầu tiên), "Nội dung" `mt-o-ten` (placeholder "Ví dụ:
   Lấy chứng chỉ AWS Cloud Practitioner").
3. "Thêm" `mt-o-luu` hoặc Enter trong ô nội dung → `goal_save`. "Hủy" `mt-o-huy`, ✕ hoặc Esc đóng.
   Lỗi hiện đỏ trong dialog. Mục mới xếp cuối trong nhóm anh em cùng cha.

**Sửa.** Bấm tên → dialog "Sửa mục tiêu": tầng bị khoá, đổi được nội dung và cha (trong tầng hợp lệ), nút
"Lưu". Có thêm "Xóa".

**Đã đạt.** Tick/bỏ tick checkbox ở mọi tầng → `goal_setAchieved` (`achieved_at = now` hoặc `null`).

**Xoá.** Trong dialog sửa, "Xóa" → xác nhận "Xóa mục tiêu":
- không có con: "Bạn chắc chắn muốn xóa mục tiêu này?";
- có con: "Xóa mục tiêu này sẽ xóa cả <n−1> mục tiêu con bên dưới (tổng <n> mục). Tiếp tục?".
UI gửi `confirmed_count = n` (đếm cả nhánh ở phía UI); core đếm lại, khớp thì xoá mềm cả nhánh, toast "Đã xóa mục tiêu".

**Chỉ ở mục tiêu tuần:**
- "→ Actually Output" `[data-id=<id>-sang-ao]` → `goal_toTask`: tạo việc ở cột nhập nhanh với cùng tên,
  `source_goal_id` = id mục tiêu; toast "Đã tạo việc ở Actually Output".
- "→ Lộ trình" `[data-id=<id>-sang-lt]` → chuyển sang trang Lộ trình dài hạn và mở dialog "Thêm việc dài hạn"
  điền sẵn tên (không gọi core, không lưu liên kết). Xem [roadmap.md](roadmap.md).

## Quy tắc

- **BR-GOAL-01 Ba tầng cố định.** `year` không có cha; `quarter` phải có cha là `year`; `week` phải có cha là
  `quarter`. Cha phải tồn tại và chưa xoá.
- **BR-GOAL-02 Không đổi tầng.** Sửa một mục tiêu với `level` khác tầng đã lưu bị từ chối. Đổi cha thì được.
- **BR-GOAL-03 (gốc BR-15) Tiến độ.** Với mục tiêu `quarter`: `week_total` = số mục tiêu tuần con chưa xoá,
  `week_achieved` = số đã đạt, `progress_percent = round(achieved / total × 100)`; `null` khi không có con
  (UI ẩn thanh). Ví dụ 1/3 → 33%. Mục tiêu `year` cũng được core tính (gộp mọi mục tiêu tuần cháu) nhưng UI
  không hiển thị. Mục tiêu `week` luôn 0/0.
- **BR-GOAL-04 Tick thủ công.** Đạt 100% không tự tick mục tiêu cha; hoàn thành việc tạo từ mục tiêu cũng
  không tick mục tiêu.
- **BR-GOAL-05 Xoá cả nhánh có xác nhận số lượng.** `confirmed_count` phải bằng đúng số mục sẽ xoá (gồm chính
  nó); lệch (ví dụ máy khác vừa thêm con qua sync) → CONFLICT kèm `details.count` = số thực tế, không xoá gì.
- **BR-GOAL-06 Không tạo việc trùng.** `goal_toTask` bị từ chối nếu đang có việc chưa xoá, **chưa xong** với
  `source_goal_id` này. Việc cũ đã xong hoặc đã xoá thì tạo được việc mới. Core cho phép mọi tầng, UI chỉ
  hiện nút ở tầng tuần.
- **BR-GOAL-07 Giới hạn chữ.** Nội dung mục tiêu 1–300 ký tự (sau `trim`, NFC). Việc tạo ra dùng giới hạn tên
  việc 200 ký tự.
- **BR-GOAL-08 Thứ tự.** Theo tầng (năm, 3 tháng, tuần), rồi `position` trong nhóm cùng cha. Không có thao tác
  sắp xếp lại.
- **BR-GOAL-09 Sau merge.** Con của mục tiêu đã bị xoá (trên máy khác) cũng bị xoá theo, tối đa hai tầng
  ([merge.rs](../../../crates/core/src/sync/merge.rs)).

## Trạng thái & lỗi

Mỗi mục tiêu: mở ⇄ đã đạt (`achieved_at`); xoá mềm (`deleted_at`).

| Reason | Code | Thông báo |
|---|---|---|
| `invalid_parent_level` (năm có cha) | VALIDATION | "Mục tiêu 1 năm không có mục tiêu cha" |
| `parent_required` (3 tháng) | VALIDATION | "Mục tiêu 3 tháng phải thuộc một mục tiêu 1 năm" |
| `invalid_parent_level` (3 tháng) | VALIDATION | "Mục tiêu 3 tháng phải thuộc mục tiêu 1 năm" |
| `parent_required` (tuần) | VALIDATION | "Mục tiêu tuần phải thuộc một mục tiêu 3 tháng" |
| `invalid_parent_level` (tuần) | VALIDATION | "Mục tiêu tuần phải thuộc mục tiêu 3 tháng" |
| `parent_goal_not_found` | NOT_FOUND | "Không tìm thấy mục tiêu cha" |
| `goal_not_found` | NOT_FOUND | "Không tìm thấy mục tiêu này" |
| `cannot_change_level` | VALIDATION | "Không thể đổi tầng của mục tiêu đã tạo" |
| `goal_subtree_count_mismatch` | CONFLICT | "Số mục tiêu con đã thay đổi (hiện có N mục)" |
| `goal_task_already_exists` | CONFLICT | "Việc này đã có ở Actually Output" |
| `empty_text` / `text_too_long` | VALIDATION | "Nội dung không được để trống" / "Nội dung không được vượt quá N ký tự" |

## Dữ liệu

Bảng `goal` (đồng bộ): `level` (`year|quarter|week`), `parent_id`, `title`, `achieved_at`, `position`, cùng
cột chung. Bảng `task.source_goal_id` trỏ về mục tiêu. DTO `Goal { id, parent_id, level, title, achieved,
week_total, week_achieved, progress_percent }`; `goal_tree` trả danh sách phẳng, UI tự dựng cây.

## Commands

| Command | Input | Trả về |
|---|---|---|
| `goal_tree` | — | `{ goals: Goal[] }` |
| `goal_save` | `{ id?, level, parent_id?, title }` | `Goal` |
| `goal_setAchieved` | `{ id, achieved }` | `Goal` |
| `goal_delete` | `{ id, confirmed_count }` | `{ deleted: n }` |
| `goal_toTask` | `{ id }` | `Task` (ở `inbox`) |

Event: `data_changed` (`["goals"]`; `goal_toTask` thêm `"tasks"`).

## Giao diện

- Desktop: [GoalsPage.svelte](../../../ui/src/pages/GoalsPage.svelte) `[data-id=trang-muc-tieu]`, menu `[data-id=menu-muc-tieu]`, mô tả "Năm →
  3 tháng → tuần. Mục tiêu tuần bấm một cái là thành việc cụ thể." Nối "→ Lộ trình" trong
  [App.svelte](../../../ui/src/App.svelte) (`onGoalToRoadmap`).
- Điện thoại: tab "Thêm" → "Mục tiêu" (`[data-id=di-muc-tieu]`), trang nhúng trong `khung-muc-tieu` với nút
  "← Thêm". Thẻ ở màn Thêm tóm tắt "<a> mục tiêu năm · <b> mục tiêu tuần"
  ([MoreScreen.svelte](../../../ui/src/mobile/MoreScreen.svelte)).

## Kiểm thử

- Rust [core_rules.rs](../../../crates/core/tests/core_rules.rs): `ac_39_40_41_goals_and_p08` (sai tầng cha,
  tiến độ 33% → 100% mà cha chưa tick, `goal_toTask` lần hai → CONFLICT, việc xong không tick mục tiêu, xoá
  sai số lượng → CONFLICT với `count`, xoá cả cây).
- Chưa có test UI và chưa có file verify cho trang này.

## Ghi chú

- Mục tiêu có nội dung 201–300 ký tự lưu được, nhưng "→ Actually Output" sẽ lỗi "Nội dung không được vượt quá
  200 ký tự" vì tên việc tối đa 200.
- Danh sách cha trong dialog liệt kê mọi mục tiêu của tầng trên, kể cả mục đã đạt.

**Lệch spec gốc** (`WebNOcode_ideas.md`):
- UC-13: gốc chỉ nói thêm/sửa/xoá; code còn cho đổi cha khi sửa.
- BR-15: gốc chỉ định nghĩa tiến độ cho mục tiêu 3 tháng; core tính cả cho mục tiêu năm nhưng không hiển thị.
