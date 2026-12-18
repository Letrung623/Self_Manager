# Actually Output

The home page: a task matrix of four quadrants (Deadline, Quan trọng, Không
quan trọng lắm, Nhờ người khác) and a quick-add inbox. Tasks moved into Quan
trọng or Không quan trọng lắm must get a due date.

## Sub-features

- `ao-add` adds a task to the inbox from the quick-add box.
- `ao-move-important` drags an inbox task into Quan trọng and sets its due date.
- `ao-move-cancel` cancels the due-date dialog and the task stays in the inbox.
- `ao-done` ticks a task done and it moves to Những việc đã xong.
- `ao-detail` opens a task's detail dialog by clicking its title.

## How to get to it (user POV)

- It opens on app start, or choose `Actually Output` in the sidebar (`[data-id=menu-actually-output]`).
- Quick add: type in `Nhập nhanh`, then press Enter or choose `＋`.
- Move: drag a card onto a quadrant. The coloured move buttons only show on narrow (phone) layouts or on keyboard focus.

## Driving it with playwright-cli

Preconditions:

- Fresh instance `a` from `verify.ps1 start`, doctor all `ok`, welcome dialog closed.
- `verify.ps1 db "select count(*) as n from task"` returns `n: 0`.

- **Add.** Type a title and add it.
  Run `playwright-cli -s=a fill '[data-id=o-nhap-nhanh]' 'Viết báo cáo verify'`, then `playwright-cli -s=a click '[data-id=nut-them-nhanh]'`.
  Result: `find "Viết báo cáo verify"` shows a `group` with that button inside `[data-id=cot-nhap-nhanh]`, and the DB row has `quadrant: "inbox"` and `due_at: null`.
- **Drag to Quan trọng.** Run `playwright-cli -s=a drag '[data-id=cot-nhap-nhanh] [role=group]' 'role=region[name="Quan trọng"]'`.
  Result: the dialog `[data-id=o-chon-han]` opens with heading `Chọn hạn chót`; `Giờ (24h)` is prefilled `21:00`.
- **Set the due date.** Run `playwright-cli -s=a fill '[data-id=o-han-ngay]' '2026-12-30'`, then `playwright-cli -s=a click '[data-id=o-chon-han-xong]'`.
  Result: the card sits in `region "Quan trọng"` showing `30/12 21:00`, and the quadrant counter reads `1`.
  The DB row has `quadrant: "important"` and `due_at` equal to 2026-12-30 14:00 UTC.
- **Cancel instead.** Drag again, then `playwright-cli -s=a click '[data-id=o-chon-han-huy]'`. The task stays in the inbox and the DB is unchanged.
- **Proof.** Run `playwright-cli -s=a snapshot '[data-id=ma-tran]' --filename=target/verify-evidence/actually-output/matrix.aria.md` and `playwright-cli -s=a screenshot --filename=target/verify-evidence/actually-output/matrix.png`.
  Also save `verify.ps1 db "select title, quadrant, due_at from task"` to `task-rows.json`.

## Gotchas

- `[title="Chuyển sang Quan trọng"]` buttons exist in the DOM but are hidden on desktop width. A click times out with "element is not visible". Use drag.
- The date input is `type=date`, so `fill` needs `yyyy-mm-dd`. A `dd/mm/yyyy` value is silently ignored: the dialog stays open and nothing is saved.
- Due dates are stored as UTC milliseconds. The machine is UTC+7, so 21:00 local is 14:00 UTC.
- A click that fails with "intercepts pointer events" means a dialog is still open, usually the welcome dialog.
