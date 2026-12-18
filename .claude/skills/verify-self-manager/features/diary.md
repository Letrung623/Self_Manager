# Diary

A private daily journal behind a 6-digit PIN. Pages are encrypted on disk. The
first visit sets the PIN and shows a recovery code. Today's page saves itself
while the user types.

## Sub-features

- `diary-setup` sets a 6-digit PIN twice and shows the recovery code.
- `diary-write` writes today's page; it autosaves about 1 second after typing stops.
- `diary-lock` locks the diary with `Khóa lại`.
- `diary-unlock` unlocks with the PIN keypad.
- `diary-at-rest` keeps the stored page unreadable in the database.

## How to get to it (user POV)

- Choose `Nhật ký` in the sidebar (`[data-id=menu-nhat-ky]`).

## Driving it with playwright-cli

Preconditions:

- Fresh instance `a`, doctor all `ok`, welcome dialog closed, Diary page open.
- `[data-id=man-thiet-lap-pin]` shows the heading `Đặt mã PIN Nhật ký`.

- **Set the PIN.** Press keypad buttons 1 2 3 4 5 6 twice. Run `playwright-cli -s=a click 'role=button[name="1"]'` for each digit.
  Result: the heading `Mã khôi phục của bạn` appears with the code. Save it to the evidence folder, then choose `Tôi đã chép lại`.
- **Write.** Run `playwright-cli -s=a fill '[data-id=o-viet-nhat-ky]' 'Hôm nay test verify'`, then wait 2 seconds for the autosave.
  Result: `verify.ps1 db "select date, length(ciphertext) as bytes, ciphertext like '%verify%' as plain from diary_entry"` returns a row with `bytes` > 0 and `plain: 0`.
- **Lock.** Run `playwright-cli -s=a click '[data-id=nut-khoa-lai]'`.
  Result: `[data-id=man-khoa-pin]` shows and the page text is gone from the tree.
- **Unlock.** Click `[data-id=phim-1]` through `[data-id=phim-6]`, then `[data-id=nut-mo-khoa]`.
  Result: `[data-id=o-viet-nhat-ky]` again holds `Hôm nay test verify`.
- **Proof.** Snapshot the locked and the unlocked screens and save the DB row to `target/verify-evidence/diary/`.

## Gotchas

- Not yet run end to end with this skill. Fix this file on the first run.
- The setup keypad buttons have no `data-id`. Use role + name. The unlock keypad uses `phim-0` … `phim-9`.
- Wrong PINs add a growing wait (`Vui lòng đợi … giây`) that survives a restart. Use a fresh instance rather than waiting it out.
- The device secret sits in Windows Credential Manager under the debug test service name. A fresh data folder makes a new secret each run.
  Old test entries are not removed by `verify.ps1 stop`. Delete them by hand in Credential Manager if they pile up.
