# Timetable import

The Thời khóa biểu page turns a schedule file (.xlsx, .csv, .ics, .pdf) or a
photo into a weekly timetable in three steps: import, review and edit, then view
the week. File import reads the file on the machine with no network.

## Sub-features

- `tkb-drop-file` imports a dropped schedule file and opens the review step.
- `tkb-review` lists the imported events, marking unsure times `kiểm tra lại giờ`.
- `tkb-activate` saves with `Xong → Xem lịch` and shows the week grid.
- `tkb-manual` adds events by hand (`Tự nhập tay →`, `[data-id=them-ngay-1]` … `them-ngay-7`) at any hour, also past midnight: an end before the start means the next day (`[data-id=sk-o-qua-dem]` says so).
- `tkb-reopen` opens an earlier timetable from `Các lịch đã tạo` with `Mở lại`.
- `tkb-highlight` picks a subject in `[data-id=loc-dau-viec]` under the week and dims the others; the same button again clears it.

## How to get to it (user POV)

- Choose `Thời khóa biểu` in the sidebar (`[data-id=menu-thoi-khoa-bieu]`). With no active timetable it opens on `Nhập thời khóa biểu`. With one, it opens on the week view; to import again choose `[data-id=nut-chinh-sua-tkb]` (opens `Rà soát & chỉnh sửa`), then `⟲ Nhập lại lịch` (`[data-id=nut-nhap-lai-lich]`, which exists only on that edit screen and opens the `Các lịch đã tạo` dialog `[data-id=o-cac-lich-da-tao]`), then `+ Tạo lịch mới` (no `data-id`; use role + name).
- Phone shell: `[data-id=tab-lich]`. With no active timetable `nut-nhap-tkb` opens the import step. With one, `nut-quan-ly-tkb` opens the desktop page on its week view, and the way to import is the same as above. `nut-ve-lich` goes back.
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

  Result: the page moves to `Rà soát & chỉnh sửa · Lịch tạo ngày dd/mm/yyyy`. `[data-id=bang-su-kien]` holds one card per day; `[data-id=the-ngay-3]` and `[data-id=the-ngay-4]` have a `Mạng máy tính` row (07:00–08:45 and 09:50–11:35, room `G8.104`), each marked `kiểm tra lại giờ`.
  A yellow card reads `Một số dòng trong file chưa xếp được tự động (1):` with `Dòng 2: Đồ án cơ sở ngành (không có thứ hoặc tiết)`: the fixture has one row with no weekday or period, and it is skipped on purpose.
  The query `select t.name, count(e.id) as events, sum(e.needs_review) as review from timetable t left join event e on e.timetable_id=t.id and e.deleted_at is null where t.deleted_at is null group by t.id` returns `events: 2`, `review: 2`.
- **Refuse.** Before a real import, drop a file named `x.html` the same way. Result: a toast that starts with `Chỉ nhận file .xlsx, .csv, .ics, .pdf`, and the page stays on the import step.
- **Activate.** Click `[data-id=nut-xong-xem-lich]`.
  Result: `[data-id=luoi-lich-tuan]` shows both sessions. The review query now returns `events: 2`, `review: 0`: activating clears `needs_review` on every event.
  `verify.ps1 db "select json_extract(s.value,'$') = t.id as active from setting s join timetable t on t.deleted_at is null where s.id='active_timetable_id'"` returns `active: 1`.
- **By hand.** From the week view click `[data-id=nut-chinh-sua-tkb]`, `[data-id=nut-nhap-lai-lich]`, `role=button[name="+ Tạo lịch mới"]`, then `[data-id=nut-tu-nhap-tay]`. The edit screen opens with `Trống` on all seven day cards.
  Click `[data-id=them-ngay-1]`; the dialog `Thêm sự kiện` is prefilled with the first category, Thứ 2, 07:00–09:30. Click `[data-id=sk-o-luu]`, then `[data-id=nut-xong-xem-lich]`.
  Result: `[data-id=luoi-lich-tuan]` shows `07:00–09:30`; clicking the subject in `[data-id=loc-dau-viec]` leaves only its blocks at full opacity. Hours are two selects per field (`sk-o-bat-dau-gio`, `sk-o-bat-dau-phut`, `sk-o-ket-thuc-…`), use `select`, not `fill`. An event lasts at least 15 minutes. On a fresh instance with no category, `them-ngay-1` opens the subject dialog instead: fill `[data-id=dm-o-ten]`, click `[data-id=dm-o-luu]`, then `them-ngay-1` again.
- **Reopen.** With the imported and the hand-made timetable stored, click `[data-id=nut-chinh-sua-tkb]`, `[data-id=nut-nhap-lai-lich]`, then `Mở lại` on the one that is not `Đang dùng`.
  Result: `[data-id=bang-su-kien]` shows the events of the timetable that was clicked, and `active_timetable_id` is its id. Compare the events: timetables made on one day share a name. Try each of them, since the wrong one may show on some tries only.
- **Proof.** Snapshot `[data-id=bang-su-kien]` and `[data-id=luoi-lich-tuan]` into `target/verify-evidence/timetable-import/` and save both query results.

## Gotchas

- `Chọn file` and `Chọn ảnh` use native dialogs. Only the drop zones are reachable. The drop path sends the same bytes the app would read, so it exercises the real import.
- `Xong → Xem lịch` stays disabled while any event has a problem. A `kiểm tra lại giờ` mark is not a problem.
- Rows are written at import time, before `Xong → Xem lịch`. The review step edits rows that already exist. Saving an edited row also clears its `needs_review`.
- `Các lịch đã tạo` also renames and deletes timetables. The edit screen's `[data-id=danh-muc-dau-viec]` row adds, renames and deletes subjects; an event by hand needs one first.
- `Mở lại` in `Các lịch đã tạo` also activates that timetable, unless one of its events has a problem: then it only opens the review step.
- `setting` has columns `id` and `value`, and `value` is JSON (`"\"…\""`). Compare with `json_extract(value,'$')`.
- The fixtures in `crates/core/tests/fixtures/` (`list.csv`, `grid.xlsx`, `week.ics`, …) are the known-good inputs.
- Reading a photo runs a real AI. See [ai-reading.md](./ai-reading.md) for what can be proven offline.
