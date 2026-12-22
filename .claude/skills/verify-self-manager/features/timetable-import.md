# Timetable import

The Thời khóa biểu page turns a schedule file (.xlsx, .csv, .ics, .pdf) or a
photo into a weekly timetable in three steps: import, review and edit, then view
the week. File import reads the file on the machine with no network.

## Sub-features

- `tkb-drop-file` imports a dropped schedule file and opens the review step.
- `tkb-review` lists the imported events, marking unsure times `kiểm tra lại giờ`.
- `tkb-activate` saves with `Xong → Xem lịch` and shows the week grid.
- `tkb-manual` adds events by hand (`Tự nhập tay →`, `+ Thêm sự kiện`).

## How to get to it (user POV)

- Choose `Thời khóa biểu` in the sidebar (`[data-id=menu-thoi-khoa-bieu]`). With no active timetable it opens on `Nhập thời khóa biểu`. Otherwise it opens on the week view, which has no import button: choose `✎ Chỉnh sửa thời khóa biểu` (`[data-id=nut-chinh-sua-tkb]`), then `⟲ Nhập lại lịch` (`[data-id=nut-nhap-lai-lich]`, opens `Các lịch đã tạo`), then `+ Tạo lịch mới` (no `data-id`; use role + name).
- Drag a file onto `Kéo file vào đây` (`aria-label="Thả file lịch vào đây"`), or choose `Chọn file` (`[data-id=nut-chon-file]`).
- Photos go through the `Nhập từ ảnh (AI)` card, which needs [AI picture reading setup](./ai-reading.md).

## Driving it with playwright-cli

Preconditions:

- Fresh instance `a`, doctor all `ok`, welcome dialog closed, Timetable page open on `Nhập thời khóa biểu`.

- **Drop a file.** `Chọn file` opens a native Windows dialog that CDP cannot drive, so dispatch a real `drop` event on the drop zone with the fixture's bytes:

  ```bash
  B64=$(base64 -w0 crates/core/tests/fixtures/list.csv)
  playwright-cli -s=a eval "(() => { const b = Uint8Array.from(atob('$B64'), c => c.charCodeAt(0)); const dt = new DataTransfer(); dt.items.add(new File([b], 'list.csv', { type: 'text/csv' })); const z = document.querySelector('[aria-label=\"Thả file lịch vào đây\"]'); z.dispatchEvent(new DragEvent('dragover', { dataTransfer: dt, bubbles: true, cancelable: true })); z.dispatchEvent(new DragEvent('drop', { dataTransfer: dt, bubbles: true, cancelable: true })); return 'dropped'; })()"
  ```

  Result: the page moves to `Rà soát & chỉnh sửa`. `[data-id=bang-su-kien]` reads `Sự kiện trong tuần 2` with two `Mạng máy tính` rows (Thứ 4 07:00–08:45, Thứ 5 09:50–11:35, room `G8.104`), each marked `kiểm tra lại giờ`.
  The query `select t.name, count(e.id) as events, sum(e.needs_review) as review from timetable t left join event e on e.timetable_id=t.id and e.deleted_at is null where t.deleted_at is null group by t.id` returns `events: 2`, `review: 2`.
- **Activate.** Click `[data-id=nut-xong-xem-lich]`.
  Result: `[data-id=luoi-lich-tuan]` shows both sessions.
  `verify.ps1 db "select json_extract(s.value,'$') = t.id as active from setting s join timetable t on t.deleted_at is null where s.id='active_timetable_id'"` returns `active: 1`.
- **Proof.** Snapshot `[data-id=bang-su-kien]` and `[data-id=luoi-lich-tuan]` into `target/verify-evidence/timetable-import/` and save both query results.

## Gotchas

- `Chọn file`, `Chọn ảnh` and backup export/restore use native dialogs. Only the drop zones are reachable. The drop path sends the same bytes the app would read, so it exercises the real import.
- `Xong → Xem lịch` stays disabled while any event has a problem. A `kiểm tra lại giờ` mark is not a problem.
- Rows are written at import time, before `Xong → Xem lịch`. The review step edits rows that already exist.
- `setting` has columns `id` and `value`, and `value` is JSON (`"\"…\""`). Compare with `json_extract(value,'$')`.
- The fixtures in `crates/core/tests/fixtures/` (`list.csv`, `grid.xlsx`, `week.ics`, …) are the known-good inputs.
- Reading a photo runs a real AI. See [ai-reading.md](./ai-reading.md) for what can be proven offline.
