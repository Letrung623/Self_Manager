# Actually Output

The home page: a task matrix of four quadrants (Deadline, Quan trọng, Không
quan trọng lắm, Nhờ người khác), a quick-add inbox, and a collapsed list of done
tasks. Tasks moved into Quan trọng or Không quan trọng lắm must get a due date.

## Sub-features

- `ao-add` adds a task to the inbox from the quick-add box.
- `ao-move-important` drags an inbox task into Quan trọng and sets its due date.
- `ao-move-cancel` cancels the due-date dialog and the task stays in the inbox.
- `ao-done` ticks a matrix task done and it moves to Những việc đã xong.
- `ao-detail` opens a task's detail dialog `Chi tiết việc` by clicking its title.
- `ao-note-hover` shows a matrix task's note in a tooltip while the pointer rests on its card.
- `ao-restore` returns a done task to the quadrant it came from with `↩ Hoàn lại`; one from Quan trọng or Không quan trọng lắm that is due within 72 hours goes to Deadline, unless the owner had kept it in its board with `Hủy`. The toast names the board it landed in. Dragging a done row onto a quadrant restores it there; Quan trọng and Không quan trọng lắm ask for a due date first.
- `ao-order` reorders the inbox or a quadrant by drag (rows slide aside, also with Windows animations off; a drop in another quadrant lands in the gap shown; Escape cancels), or with Alt+↑ / Alt+↓ on a focused title.
- `ao-move-direct` drags into Deadline or Nhờ người khác, which move at once with no due-date dialog.
- `ao-delete` deletes a task from its card, its done row or its detail dialog, after a confirm.
- `ao-penalty` shows a task's penalty once its due time has passed: a dialog, then a strip above the board until the user says it is served.

## How to get to it (user POV)

- It opens on app start, or choose `Actually Output` in the sidebar (`[data-id=menu-actually-output]`).
- Quick add: type in the box under the heading `Nhập nhanh`, then press Enter or choose `＋`.
- Move: drag a card onto a quadrant. The coloured move buttons show in a window of 900 px or less, or while focus is inside the card.
- Done: tick the card's checkbox `Đánh dấu xong`. Matrix cards have it; inbox cards do not. A done row has a ticked checkbox without a name, and unticking it restores the task.
- Delete: choose the bin on a card or done row (`[data-id=nut-xoa-<task id>]`, named `Xóa “<title>”`), or `Xóa` in the detail dialog (`[data-id=ct-xoa]`).

## Driving it with playwright-cli

Preconditions:

- Fresh instance `a` from `verify.ps1 start`, doctor all `ok`, welcome dialog closed.
- `verify.ps1 db "select count(*) as n from task"` returns `n: 0`.

- **Add.** Type a title and add it.
  Run `playwright-cli -s=a fill '[data-id=o-nhap-nhanh]' 'Viết báo cáo verify'`, then `playwright-cli -s=a click '[data-id=nut-them-nhanh]'`.
  Result: `find "Viết báo cáo verify"` shows a `group` with that button inside `[data-id=cot-nhap-nhanh]`, and the DB row has `quadrant: "inbox"` and `due_at: null`.
- **Drag to Quan trọng.** With one task in the inbox (with more, name the card: `[role=group]:has-text("…")`), run `playwright-cli -s=a drag '[data-id=cot-nhap-nhanh] [role=group]' 'role=region[name="Quan trọng"]'`.
  Result: the dialog `[data-id=o-chon-han]` opens with heading `Chọn hạn chót`; `Giờ (24h)` is prefilled `21:00`.
- **Set the due date.** Pick a date more than 3 days ahead, e.g. `playwright-cli -s=a fill '[data-id=o-han-ngay]' '2027-12-15'`, then `playwright-cli -s=a click '[data-id=o-chon-han-xong]'`.
  Result: the card sits in `region "Quan trọng"` showing `⏰ 15/12 21:00`, and the quadrant counter reads `1`.
  The DB row has `quadrant: "important"` and `due_at` equal to 2027-12-15 14:00 UTC (`1828879200000`).
- **Cancel instead.** Add a second task, drag it, then `playwright-cli -s=a click '[data-id=o-chon-han-huy]'`. The task stays in the inbox and its row keeps `quadrant: "inbox"`, `due_at: null`.
- **Move without a date.** Run `playwright-cli -s=a drag '[data-id=cot-nhap-nhanh] [role=group]' '[data-id=o-nho]'`. No dialog opens and the row has `quadrant: "delegated"`. `[data-id=o-deadline]` works the same way, with another inbox task added first.
- **Reorder.** With two or more inbox tasks, focus the title of the last one (click it, then Escape) and `press Alt+ArrowUp`. It moves up one place.
- **Detail.** Run `playwright-cli -s=a click 'role=button[name="Viết báo cáo verify"]'`.
  Result: `dialog "Chi tiết việc"` with `Tên việc` and `Hạn chót` filled. Escape closes it; after an edit it asks `Bỏ thay đổi?` first.
- **Note and hover.** In the detail dialog fill `[data-id=ct-ghi-chu]` with `Ghi chú thử`, then click `[data-id=ct-luu]`. The card now shows `📝` before its due chip.
  Run `playwright-cli -s=a hover 'role=button[name="Viết báo cáo verify"]'`, then read the tooltip with `eval`:
  `(() => { const t = document.querySelector('[role=tooltip]'); return t.textContent.trim() + ' ' + getComputedStyle(t).visibility + ' ' + document.querySelector('[aria-describedby]').getAttribute('aria-describedby') })()`
  returns `Ghi chú thử visible ghi-chu-<task id>`, and `hidden` in the middle once the pointer has left the card (`mousemove 5 5`). The DB row has `note: "Ghi chú thử"`.
- **Done.** Run `playwright-cli -s=a check 'role=region[name="Quan trọng"] >> role=checkbox[name="Đánh dấu xong"]'`, then `playwright-cli -s=a click '[data-id=nut-mo-da-xong]'`.
  Result: `[data-id=khu-da-xong-noi-dung]` holds the task with the chip `từ Quan trọng` and `↩ Hoàn lại`.
  `verify.ps1 db "select title, completed_at is not null as done, completed_from from task"` returns `done: 1`, `completed_from: "important"`.
- **Restore.** Click `role=button[name="↩ Hoàn lại"]`. The row is back in `important` with `done: 0` and `completed_from: null`.
- **Delete.** Add a task `Việc để xóa`, click `role=button[name="Xóa “Việc để xóa”"]`, then `role=dialog[name="Xóa việc"] >> role=button[name="Xóa"]`.
  Result: the card is gone and the row has `deleted_at` set. The row itself stays.
- **Penalty.** Add a task, drag it to Deadline, set yesterday in `ct-han-ngay`, any time in `ct-han-gio` and `Rửa chén` in `ct-phat`, then click `ct-luu`.
  Result: within a minute the dialog `[data-id=o-phat-kich-hoat]` (`⚡ Hình phạt đã kích hoạt`) names the task and `Rửa chén`. `[data-id=pk-de-sau]` closes it and the strip `[data-id=dai-dang-chiu-phat]` stays; `[data-id=nut-xem-phat]` opens the dialog again and `[data-id=pk-da-chiu]` clears both. Finish this step before going on: the dialog covers the sidebar.
- **Proof.** Snapshot `role=region[name="Quan trọng"]` (or `[data-id=trang-actually-output]` for the whole page) into `target/verify-evidence/actually-output/` and save the `task` rows.

## Gotchas

- `[title="Chuyển sang Quan trọng"]` buttons are hidden at desktop width unless focus is inside the card. A plain click times out with "element is not visible". Use drag.
- The date input is `type=date`, so `fill` needs `yyyy-mm-dd`. A `dd/mm/yyyy` value leaves the date empty: the dialog stays open with `Vui lòng chọn ngày và giờ hạn chót` and nothing is saved.
- A due date 72 hours away or less sends the task to Deadline instead of Quan trọng, with the toast `Còn dưới 3 ngày nên việc vào thẳng ô Deadline`. Only the phone's toast has the `Hủy` that keeps it in the board ([phone-shell.md](./phone-shell.md), `ph-keep`). Pick a date further out. `2027-12-15` stops working on 2027-12-12.
- The note tooltip is shown by CSS `:hover` through `visibility`; its `display` is always `block`, so do not judge by that. An ARIA snapshot taken after `hover` does not include it; read it with `eval` as above. Inbox cards have no tooltip and no `Đánh dấu xong` checkbox.
- A card's title is also part of its delete button's name. The CLI's `role=button[name="…"]` matches the whole name; `getByRole` in `run-code` matches part of it and finds both, so use `page.locator('role=…')` there.
- Due dates are stored as UTC milliseconds. The machine is UTC+7, so 21:00 local is 14:00 UTC.
- A date and time for a Deadline task are set in its detail dialog (`ct-han-ngay`, `ct-han-gio`).
- Done is `task.completed_at`; there is no `done_at` column.
- A click that fails with "intercepts pointer events" means a dialog is still open, usually the welcome dialog.
