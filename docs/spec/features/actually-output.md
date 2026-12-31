---
summary: Ma trận 4 ô Actually Output — nhập nhanh, xếp ô, hạn chót bắt buộc, tự đẩy 3 ngày, quá hạn, xong/hoàn lại, xoá, sửa chi tiết.
code: [crates/core/src/tasks/mod.rs, crates/core/src/service.rs, crates/app/src/commands.rs, ui/src/pages/ActuallyOutputPage.svelte, ui/src/mobile/TodayScreen.svelte, ui/src/mobile/moveTask.ts, ui/src/lib/format.ts]
tables: [task, penalty_event, setting]
related: [penalties.md, goals.md, mobile-android.md, sync-pairing.md, ../data-model.md, ../commands.md, ../deviations.md]
---
# Actually Output

## Mục đích

Trang chính của app. Người dùng chỉ ghi việc có **đầu ra kiểm chứng được** (UI: "“Học tiếng Anh”
không tính, “Học xong 3 câu giao tiếp” mới tính"), gõ nhanh vào cột nhập nhanh (`inbox`), rồi xếp
vào một trong bốn ô: Deadline, Quan trọng, Không quan trọng lắm, Nhờ người khác. Việc trong
Quan trọng / Không quan trọng lắm bắt buộc có hạn chót và tự nhảy sang Deadline khi còn ≤ 3 ngày.
Quá hạn ở Deadline thì kích hoạt hình phạt (xem [penalties.md](penalties.md)).

## Hành vi

**Nhập nhanh (desktop).** 1. Gõ vào ô `[data-id=o-nhap-nhanh]` (placeholder "Ví dụ: Gửi CV thực tập
FPT"). 2. Enter hoặc nút "＋" `[data-id=nut-them-nhanh]`. 3. UI `trim()`; chuỗi rỗng thì không gọi
gì. 4. Gọi `task_create` → việc vào `inbox`, xếp cuối cột. 5. Ô nhập được xoá, danh sách tải lại.

**Xếp vào ô (desktop).** Nhấn chuột vào thẻ và kéo ngay sang ô `role=region` có `aria-label` là tên ô. Thẻ theo chuột; ô
đang nhắm có viền đậm và mở chỗ trống (thẻ mờ, viền đứt) đúng nơi việc sẽ nằm, các việc khác trượt ra. Thả thì việc nằm đúng
chỗ đó. Esc hoặc thả ngoài các ô → không đổi gì. Gần mép trên / dưới cửa sổ thì trang tự cuộn. Đang kéo thì thay đổi từ nơi
khác đợi thả xong mới hiện.
Các nút màu "Chuyển sang …" trên thẻ có trong DOM nhưng chỉ hiện ở bố cục hẹp (hoặc khi thẻ có focus).
- Thả vào **Deadline** / **Nhờ người khác**: gọi ngay `task_move` (giữ `due_at` cũ). Toast
  "Đã chuyển sang ô <tên ô>".
- Thả vào **Quan trọng** / **Không quan trọng lắm**: mở dialog `[data-id=o-chon-han]` "Chọn hạn chót".
  Ngày `[data-id=o-han-ngay]` (type=date) điền sẵn ngày hạn cũ nếu có; giờ `[data-id=o-han-gio]` điền
  giờ cũ hoặc **21:00**. Nút "Đưa vào ô" `[data-id=o-chon-han-xong]`; "Hủy" `[data-id=o-chon-han-huy]`,
  ✕ hoặc Esc đóng dialog, việc về chỗ cũ. Trong lúc hỏi, việc vẫn hiện ở chỗ đã thả.
  - UI kiểm trước: thiếu ngày/giờ → "Vui lòng chọn ngày và giờ hạn chót"; ≤ bây giờ → "Hạn chót phải ở tương lai".
  - Core trả ô thực tế. Nếu là `deadline` (vì còn ≤ 72 giờ) → toast "Còn dưới 3 ngày nên việc vào
    thẳng ô Deadline"; ngược lại "Đã chuyển sang ô <tên ô>". Lỗi core hiện ngay trong dialog.

**Sắp xếp lại.** Desktop: kéo thẻ lên xuống trong **cùng ô** (hoặc cùng cột nhập nhanh), các việc khác trượt ra nhường chỗ.
Không hỏi lại hạn chót. Bàn phím: `Alt+↑` / `Alt+↓` khi tên việc đang có focus. Điện thoại: giữ
việc rồi kéo (xem dưới), hoặc cùng phím `Alt+↑` / `Alt+↓`. Gọi `task_reorder`.

**Đóng cửa sổ.** Bấm ra ngoài, ✕ hoặc Esc; điện thoại thêm vuốt xuống. Đã sửa mà chưa lưu → hỏi "Bỏ thay đổi?".
Nút "Hủy" đóng luôn, không hỏi.

**Thẻ việc.** Hiện: tên (bấm mở chi tiết), chip đỏ "Quá hạn" nếu `overdue`, 🎁 nếu có thưởng riêng,
⚡ nếu có phạt riêng, "👤 <tên>" nếu có người nhận, "⏰ dd/MM HH:mm" nếu có hạn, chip thời gian còn lại
(chỉ ở ô Deadline, khi chưa quá hạn: "còn N giờ" nếu < 24 giờ — tối thiểu 1 — ngược lại "còn N ngày"),
chip "↪ tự đẩy từ <ô cũ>" nếu `auto_pushed_from`. Đầu mỗi ô có bộ đếm số việc. UI cập nhật đồng hồ
mỗi 30 giây và tải lại khi có event `data_changed` hoặc `penalty_created`.

**Đánh dấu xong.** Checkbox "Đánh dấu xong" trên thẻ ở 4 ô (thẻ inbox không có checkbox). Gọi
`task_complete`. Toast "🎁 Thưởng: <text>" nếu việc có thưởng riêng, ngược lại "Đã hoàn thành việc".

**Những việc đã xong.** Khu `[data-id=khu-da-xong]`, mặc định thu gọn; nút `[data-id=nut-mo-da-xong]`
hiện "✓ <tổng số>" và "Những việc đã xong". Mở ra: mỗi dòng có tên, chip "từ <ô gốc>", nút
"↩ Hoàn lại"; bỏ tick checkbox cũng là Hoàn lại. Mới nhất lên đầu, mỗi trang 50 dòng, nút
"Xem thêm việc đã xong" tải trang tiếp. Kéo một dòng đã xong lên một ô = hoàn lại vào ô đó (ô
Quan trọng / Không quan trọng lắm vẫn hỏi hạn chót).
- Hoàn lại không chọn ô: về `completed_from`, toast "Đã trả “<tên>” về ô <ô việc thật sự vào>" (còn ≤ 3 ngày thì vào Deadline).

**Chi tiết việc.** Bấm tên việc (cả ở inbox) → dialog `[data-id=o-chi-tiet-viec]` "Chi tiết việc":
"Tên việc" `ct-ten`, "Hạn chót" `ct-han-ngay` + "Giờ" `ct-han-gio`, "Nhờ ai" `ct-nho-ai` (chỉ khi việc ở
ô Nhờ người khác), "Địa chỉ / Link" `ct-link` (+ nút "Mở" khi link đã lưu bắt đầu bằng http/https),
"Ghi chú" `ct-ghi-chu`, "🎁 Thưởng nếu xong" `ct-thuong`, "⚡ Phạt nếu trễ" `ct-phat`.
- "Lưu" `[data-id=ct-luu]` gửi `task_update` với toàn bộ trường. Có ngày mà để trống giờ → desktop
  dùng **23:59**. Xoá ngày → gửi `due_at: null`. Lỗi hiện trong dialog.
- "Xóa" `[data-id=ct-xoa]` → hộp xác nhận "Xóa việc": "Bạn chắc chắn muốn xóa “<tên>”? Các hình phạt
  đã kích hoạt vẫn giữ nguyên." → `task_delete`, toast "Đã xóa việc".

**Xoá nhanh (desktop).** Mỗi thẻ ở 4 ô, mỗi mảnh ở cột nhập nhanh và mỗi dòng đã xong có nút thùng rác
(SVG nét, màu `--nguy-hiem`) `[data-id=nut-xoa-<id>]` (title "Xóa việc"; hover/focus nền đỏ nhạt). Bấm → cùng hộp xác nhận
"Xóa việc" như trên → `task_delete`, toast "Đã xóa việc".

**Điện thoại** ([TodayScreen.svelte](../../../ui/src/mobile/TodayScreen.svelte), tab "Actually Output"):
- Mỗi lúc chỉ hiện **một ô**; thanh tab `[data-id=chuyen-o]` (`tab-o-deadline`, `tab-o-quan-trong`,
  `tab-o-khong-qt`, `tab-o-nho`, nhãn ngắn "Không QT", "Nhờ người"). Vuốt ngang ≥ 50 px (và |dx| ≥ 1,5·|dy|)
  sang ô kế; ở ô cuối vuốt tiếp thì sang tab Pomodoro. Ô trống: "Ô này trống. Thêm việc ở Nhập nhanh nhé."
- Nhập nhanh `[data-id=khoi-nhap-nhanh]` → toast "Đã thêm vào chờ xếp"; việc chờ hiện dạng chip
  `cho-xep-<id>`. Chạm chip → sheet "Xếp vào ô nào?"; kéo chip lên ô/tab.
- **Kéo.** Chip chờ xếp: chạm và kéo là đi ngay (từ 8 px, mọi hướng), nên muốn cuộn trang thì vuốt ở chỗ khác. Việc trong ô:
  giữ yên 0,4 giây → việc lắc nhẹ, máy rung nhẹ, từ đó kéo được; nhúc nhích ≥ 8 px trước lúc đó là cuộn hoặc vuốt như thường,
  giữ rồi thả tại chỗ thì không mở gì.
  - Việc đang kéo hiện ngay trong ô đang mở, ở đúng chỗ nó sẽ nằm (mờ, viền đứt), các việc khác trượt ra nhường chỗ. Kéo lên
    xuống để chọn chỗ, với việc từ ô nào cũng vậy. Ngón tay ở trên tab hoặc phía trên danh sách = đầu ô.
  - Kéo sang mép trái / phải của ô đang mở → 0,25 giây sau chuyển sang ô bên cạnh; giữ ở mép thì cứ 0,7 giây qua thêm một ô.
    Dừng trên tab của ô khác 0,25 giây cũng mở ô đó.
  - Kéo gần mép trên / dưới màn hình → trang tự cuộn, càng sát mép càng nhanh, nên danh sách chờ xếp dài vẫn kéo lên được.
  - Thả trong ô cũ → đổi thứ tự. Thả ở ô khác → chuyển ô, nằm đúng chỗ đã thả. Quan trọng/Không QT chỉ mở sheet hỏi hạn khi
    việc chưa có hạn, hoặc hạn còn ≤ 3 ngày; trong lúc đó việc vẫn hiện ở chỗ đã thả, đóng sheet thì nó về chỗ cũ.
    Thả ngoài các ô → không đổi gì, màn trở về ô cũ.
  - Đang kéo thì thay đổi từ nơi khác (đồng bộ, AI) đợi thả xong mới hiện.
- **Hủy đẩy sang Deadline.** Thả, lưu sheet chuyển ô hoặc đổi hạn trong chi tiết mà việc bị đẩy sang Deadline (≤ 3 ngày) →
  toast "Còn dưới 3 ngày nên việc vào thẳng ô Deadline" có nút "Hủy" `[data-id=nut-thong-bao]` trong đúng 5 giây. Bấm → việc
  ở lại ô đã chọn, giữ hạn và chỗ đã thả (BR-AO-14), toast "Đã giữ việc ở ô <tên>". Việc tự bị đẩy vì tới gần hạn thì không có
  nút; desktop cũng không có.
- Sheet chuyển ô `sheet-chuyen-o`: sửa được tên (`s-ten`), chọn ô (`s-o-<id>`), ngày `s-ngay`, giờ `s-gio`
  (mặc định 21:00). Kiểm bằng [`checkMove`](../../../ui/src/mobile/moveTask.ts): "Hãy nhập tên việc",
  "Ngày hoặc giờ không hợp lệ", "Ô này bắt buộc có hạn chót", "Hạn chót phải ở tương lai" (hạn cũ của
  việc được tính). Toast "Đã xếp vào ô <tên>" hoặc câu 3 ngày như desktop; màn chuyển sang ô kết quả.
- Nút "⋯" `nut-chuyen-<id>` trên thẻ mở cùng sheet đó; nút tròn `nut-xong-<id>` đánh dấu xong
  (toast "Xong! “<tên>”" hoặc thưởng). Chi tiết là sheet `sheet-chi-tiet-viec` (giờ trống → **21:00**).
- Đã xong: nút `[data-id=nut-da-xong]` "✓ Đã xong <n>", nút "↩ Hoàn" `nut-hoan-<id>`, "Xem thêm".
  Không kéo được việc đã xong lên ô.
- Xoá: nút "Xóa" `s-xoa` trong sheet chuyển ô (cả việc chờ xếp), `ct-xoa` trong chi tiết, thùng rác `nut-xoa-<id>` ở
  danh sách đã xong. Đều hỏi lại như desktop.

## Quy tắc

- **BR-AO-01 (gốc BR-01) Tự đẩy 3 ngày.** Việc chưa xong ở `important`/`minor` có `due_at − now ≤ 72 giờ`
  (`THREE_DAYS_MS`) chuyển sang `deadline`, ghi `auto_pushed_from` = ô cũ, xếp cuối ô Deadline.
  `inbox`, `delegated` không bao giờ bị đẩy. Trừ việc người dùng đã giữ lại (BR-AO-14). Ví dụ hạn 22/12 21:00: 19/12 20:59 còn ở ô cũ, 19/12 21:00 bị đẩy.
- **BR-AO-02 (gốc BR-02) Hạn chót bắt buộc.** Vào `important`/`minor` cần `due_at` (truyền vào, hoặc
  hạn cũ của việc) và `due_at > now`. Nếu lúc vào đã thoả BR-AO-01 thì việc vào thẳng `deadline`
  (`auto_pushed_from` = ô đích), kể cả khi trước đó việc đã được giữ lại. `deadline`/`delegated` không bắt buộc hạn; hạn cũ được giữ.
- **BR-AO-03 (gốc BR-03) Quá hạn.** `overdue` = ô `deadline` ∧ chưa xong ∧ có hạn ∧ `now > due_at`
  (tính khi đọc, không lưu). Đúng lúc hạn thì chưa quá hạn, sau 1 ms là quá hạn. Việc ở
  `inbox`/`delegated`/`important`/`minor` không bao giờ quá hạn.
- **BR-AO-04 Không về inbox.** Không thể chuyển hay hoàn lại việc về cột nhập nhanh.
- **BR-AO-05 Xong.** Chỉ việc ở 4 ô mới đánh dấu xong được; lưu `completed_at` và `completed_from`.
  Việc đã xong không di chuyển được bằng `task_move` (phải dùng Hoàn lại).
- **BR-AO-06 Hoàn lại.** Không chọn ô: về `completed_from`; nếu ô gốc là `important`/`minor` và hạn
  còn ≤ 72 giờ (kể cả đã qua) thì vào `deadline` với chip tự đẩy — nên có thể vào thẳng trạng thái Quá hạn.
  Việc đang được giữ lại (BR-AO-14) mà hạn chưa qua thì về đúng ô cũ và vẫn được giữ.
  Chọn ô: kiểm như BR-AO-02 rồi chuyển như `task_move`.
- **BR-AO-07 Sửa chi tiết.** Việc chưa xong ở `important`/`minor` không được xoá hạn; nếu **đổi** hạn
  thì hạn mới phải ở tương lai. Sau khi lưu, luật tự đẩy và quá hạn chạy lại ngay. Đổi hạn thì hết giữ lại (BR-AO-14);
  sửa trường khác thì không.
- **BR-AO-08 Xoá.** Xoá mềm (`deleted_at`). Hình phạt đã tạo vẫn giữ nguyên trạng thái.
- **BR-AO-09 Mở link.** Chỉ mở link bắt đầu bằng `http://` hoặc `https://` (không phân biệt hoa thường),
  mở bằng trình duyệt hệ thống.
- **BR-AO-10 Giới hạn chữ** (sau khi `trim`, chuẩn hoá NFC): tên 1–200 ký tự; link ≤ 2000; ghi chú ≤ 10000;
  thưởng, phạt ≤ 300; người nhận ≤ 100. Trường tuỳ chọn để trống được lưu là `null`.
- **BR-AO-11 Lúc chạy luật.** [`evaluate_rules`](../../../crates/core/src/tasks/mod.rs) chạy: khi mở core,
  mỗi 60 giây (vòng nền trong [lib.rs](../../../crates/app/src/lib.rs)), mỗi lần `task_list`,
  `task_update`, `task_move`, `task_keepInBoard`, `task_restore`, và sau mỗi lần merge sync / khôi phục sao lưu.
- **BR-AO-12 Thứ tự.** Trong ô: theo `position` (chuỗi fractional index), mới thêm/chuyển vào thì xuống
  cuối. `task_reorder` đổi thứ tự trong cùng cột (cả cột nhập nhanh) và chỉ ghi `position`, nên không đụng hạn chót,
  ô hay chip tự đẩy, kể cả khi máy khác vừa sửa chúng. Hai việc trùng `position` (hai máy cùng thêm) thì cả cột được
  đánh số lại.
- **BR-AO-14 Giữ lại ở ô.** `task_keepInBoard` đưa việc vừa bị đẩy từ `deadline` về ô nó bị đẩy đi (`auto_pushed_from`),
  giữ nguyên hạn, và BR-AO-01 không đẩy nó nữa cho tới khi qua hạn; qua hạn thì vào `deadline`, quá hạn và phạt như thường.
  Lưu bằng `auto_pushed_from` = chính ô đang đứng, nên đồng bộ được mà không thêm cột; `Task` trả về `auto_pushed_from: null`,
  không có chip "tự đẩy". Chuyển ô hoặc đổi hạn thì hết giữ. App bản cũ trong nhóm máy không biết nghĩa này và sẽ đẩy việc
  đi như trước. Chỉ nhận việc chưa xong, đang ở `deadline`, có `auto_pushed_from`, hạn ở tương lai. `after_id` vắng = cuối ô,
  `null` = đầu ô; việc đứng trước không còn trong ô thì xếp cuối.
- **BR-AO-13 (gốc UC-03) Danh sách xong** giữ vô thời hạn, phân trang 50, cursor là offset dạng chuỗi.

## Trạng thái & lỗi

Trạng thái suy ra từ cột: `inbox` → (ô) → xong (`completed_at`) → hoàn lại → (ô) …; xoá từ mọi trạng thái.

| Reason (`details.reason`) | Code | Thông báo (nguyên văn) |
|---|---|---|
| `task_not_found` | NOT_FOUND | "Không tìm thấy việc này" |
| `due_required` (field `due_at`) | VALIDATION | "Ô này bắt buộc có hạn chót" |
| `due_in_past` (field `due_at`) | VALIDATION | "Hạn chót phải ở tương lai" |
| `invalid_target_quadrant` | VALIDATION | "Không thể chuyển việc về cột nhập nhanh" |
| `task_already_completed` (move) | CONFLICT | "Việc đã xong, hãy dùng Hoàn lại để đưa về bảng" |
| `task_already_completed` (complete) | CONFLICT | "Việc này đã được đánh dấu xong" |
| `task_not_pushed` | CONFLICT | "Việc này không phải vừa bị đẩy sang ô Deadline" |
| `cannot_complete_inbox` | CONFLICT | "Hãy xếp việc vào một ô trước khi đánh dấu xong" |
| `after_task_not_found` | NOT_FOUND | "Không tìm thấy vị trí đích" |
| `task_not_completed` | CONFLICT | "Việc này chưa hoàn thành" |
| `link_empty` | VALIDATION | "Việc này chưa có địa chỉ / link" |
| `unsupported_link_scheme` | UNSUPPORTED | "Chỉ mở được liên kết bắt đầu bằng http:// hoặc https://" |
| `invalid_cursor` | VALIDATION | "Con trỏ phân trang không hợp lệ" |
| `empty_text` / `text_too_long` | VALIDATION | "Nội dung không được để trống" / "Nội dung không được vượt quá N ký tự" |

## Dữ liệu

Bảng `task` (đồng bộ, có `versions` theo trường): `title`, `quadrant`
(`inbox|deadline|important|minor|delegated`), `due_at` (UTC ms), `link`, `note`, `reward`, `penalty`,
`delegate_name`, `auto_pushed_from`, `position`, `completed_at`, `completed_from`, `source_goal_id`
(việc tạo từ mục tiêu tuần, xem [goals.md](goals.md)), cùng cột chung `id` (UUID v7), `created_at`,
`updated_at`, `updated_by`, `deleted_at`, `local_seq`. Đọc thêm `penalty_event` (hình phạt chờ) và
`setting.default_penalty_overdue`. DTO: `Task`, `TaskPatch` (trường vắng = không đổi, `null` = xoá),
`TaskListResponse` (5 ô, `done`, `done_count`, `done_next`, `pending_penalties`).

## Commands

| Command | Input | Trả về |
|---|---|---|
| `task_list` | `{ done_cursor? }` | `TaskListResponse` (chạy luật trước khi đọc) |
| `task_create` | `{ title }` | `Task` ở `inbox` |
| `task_update` | `{ id, patch: TaskPatch }` | `Task` |
| `task_move` | `{ id, quadrant, due_at?, after_id? }` | `Task` (ô thực tế có thể là `deadline`) |
| `task_keepInBoard` | `{ id, after_id? }` (vắng = cuối ô, null = đầu ô) | `Task` ở ô nó bị đẩy đi |
| `task_reorder` | `{ id, after_id? }` (null = lên đầu) | `Task` |
| `task_complete` | `{ id }` | `Task` |
| `task_restore` | `{ id, quadrant?, due_at? }` | `Task` |
| `task_delete` | `{ id }` | `{}` |
| `task_openLink` | `{ id }` | `{}` |

Event phát ra: `data_changed { areas: ["tasks"] }`, `penalty_created { penalties }` khi luật tạo phạt mới.

## Giao diện

- Desktop: [ActuallyOutputPage.svelte](../../../ui/src/pages/ActuallyOutputPage.svelte), trang
  `[data-id=trang-actually-output]`, mở mặc định khi khởi động, menu `[data-id=menu-actually-output]`.
  Ô: `o-deadline`, `o-quan-trong`, `o-khong-qt`, `o-nho`; cột nhập `cot-nhap-nhanh`.
- Dải phạt và popup "⚡ Hình phạt đã kích hoạt" cũng nằm trên trang này — mô tả ở [penalties.md](penalties.md).
- Điện thoại: [TodayScreen.svelte](../../../ui/src/mobile/TodayScreen.svelte) `[data-id=trang-hom-nay]`,
  sheet thay dialog. Widget Android hiển thị số việc và 3 tên đầu mỗi ô — xem [mobile-android.md](mobile-android.md).

## Kiểm thử

- Rust: [core_rules.rs](../../../crates/core/tests/core_rules.rs) — `ac_01_move_to_important_sets_due`,
  `ac_02_cancel_or_past_due_keeps_inbox`, `ac_03_due_within_72h_lands_in_deadline`,
  `ac_04_auto_push_at_exactly_72h`, `ac_05_delegated_never_pushed_or_overdue`,
  `ac_06_overdue_one_second_after_due`, `ac_11_mandatory_due_and_details_persist`,
  `ac_12_delete_task_keeps_penalty`, `ac_13_complete_and_restore`, `ac_14_restore_after_due_is_overdue`,
  `a_kept_task_stays_in_its_board_until_it_is_due`, `a_new_due_date_ends_the_keep`, `only_an_open_pushed_task_can_be_kept`,
  `p_01_p_02_p_03` (link `javascript:` bị chặn). Sync: `ac_50_field_level_merge`, `a_kept_task_stays_kept_on_the_other_device` trong
  [sync.rs](../../../crates/core/tests/sync.rs).
- UI: [mobile.test.ts](../../../ui/src/tests/mobile.test.ts) — "Move sheet", "Swipe and drag on Actually
  Output"; [pages.test.ts](../../../ui/src/tests/pages.test.ts) — "Actually Output" (gồm xoá nhanh `nut-xoa-<id>`).
- App thật: [verify feature actually-output](../../../.claude/skills/verify-self-manager/features/actually-output.md)
  và [phone-shell](../../../.claude/skills/verify-self-manager/features/phone-shell.md).

## Ghi chú

- `due_at` lưu UTC ms; UI nhập/hiện theo giờ máy. Máy UTC+7: 21:00 local = 14:00 UTC.
- Desktop báo toast khi đổi hạn trong chi tiết đẩy việc sang Deadline, nhưng không có nút "Hủy" như điện thoại.
- Desktop và điện thoại lệch nhau khi lưu chi tiết với giờ trống: desktop 23:59, điện thoại 21:00.
- Sheet điện thoại gửi cả ngày khi chuyển sang Deadline/Nhờ người khác; core không kiểm hạn quá khứ ở
  hai ô này nên việc có thể vào Deadline và quá hạn ngay.

**Lệch spec gốc** (`WebNOcode_ideas.md`):
- Gốc (UC-04) muốn popup mở cho mỗi việc mới bị phạt, liệt kê mọi câu phạt; code mở popup một hình
  phạt mỗi lần kèm "Còn N hình phạt nữa", và chỉ khi trang Actually Output đang mở.
- Gốc (UC-04) liệt kê "lúc 00:00" như một thời điểm chạy luật; code chạy theo chu kỳ 60 giây, không có
  mốc riêng 00:00.
