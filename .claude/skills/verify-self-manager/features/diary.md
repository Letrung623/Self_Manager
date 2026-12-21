# Diary

A private daily journal behind a 6-digit PIN. Pages are encrypted on disk. The
first visit sets the PIN and shows a recovery code. Today's page saves itself
while the user types. The diary locks itself when the window has been in the
background for about a minute.

## Sub-features

- `diary-setup` sets a 6-digit PIN twice, confirms it, and shows the recovery code.
- `diary-write` writes today's page; it autosaves about 1 second after typing stops.
- `diary-lock` locks the diary with `🔒 Khóa lại`.
- `diary-unlock` unlocks with the PIN keypad and `Mở khóa`.
- `diary-at-rest` keeps the stored page unreadable in the database.

## How to get to it (user POV)

- Choose `Nhật ký` in the sidebar (`[data-id=menu-nhat-ky]`).

## Driving it with playwright-cli

Preconditions:

- Fresh instance `a`, doctor all `ok`, welcome dialog closed, Diary page open.
- `verify.ps1 focus` has just brought the window to the front (see Gotchas).
- `[data-id=man-thiet-lap-pin]` shows the heading `Đặt mã PIN Nhật ký`.

- **Set the PIN.** Press 1 2 3 4 5 6 twice with `playwright-cli -s=a click '[data-id=man-thiet-lap-pin] >> role=button[name="1"]'` (one call per digit).
  Then run `playwright-cli -s=a click 'role=button[name="Xác nhận tạo PIN"]'`.
  Result: the heading `Mã khôi phục của bạn` appears with the code. Save it to the evidence folder, then choose `Tôi đã chép lại`.
  The page then shows the lock screen `Nhật ký đang khóa`: setup does not unlock the diary.
- **Unlock.** Click `[data-id=phim-1]` through `[data-id=phim-6]`, then `[data-id=nut-mo-khoa]`.
  Result: `[data-id=o-viet-nhat-ky]` appears.
- **Write.** Run `playwright-cli -s=a fill '[data-id=o-viet-nhat-ky]' 'Hôm nay test verify'`, then wait 2 seconds for the autosave.
  Result: `verify.ps1 db "select date, length(ciphertext) as bytes, instr(cast(ciphertext as text),'verify')>0 as plain from diary_entry"` returns `bytes` > 0 and `plain: 0`.
- **Lock.** Run `playwright-cli -s=a click '[data-id=nut-khoa-lai]'`.
  Result: the heading `Nhật ký đang khóa` shows and the page text is gone from the tree.
- **Unlock again.** Same keypad steps. `eval "document.querySelector('[data-id=o-viet-nhat-ky]').value"` returns `Hôm nay test verify`.
- **Proof.** Snapshot the locked and the unlocked screens and save the DB row to `target/verify-evidence/diary/`.

## Gotchas

- The app locks the diary once its window has been out of focus for 60 seconds, and re-locks every second after that. A window driven over CDP is never focused, so unlocking appears to do nothing: the lock screen comes straight back, with no error and no failed attempt recorded.
  Run `verify.ps1 focus` before the diary steps, and do not click other windows while driving. `playwright-cli run-code "page.bringToFront()"` does not help.
- Without `focus`, unlocking works only in the first 60 seconds after `start`. After that the lock screen returns about a second after each unlock, even on an instance that was never focused.
- Intermittent product bug, seen once on 2026-12-21: after `focus`, the app still treated the window as in the background and relocked about a second after each unlock (`diary_locked` with `{"reason":"background"}`). A second run the same day, with `focus` and no other window clicked, kept the diary open through write, lock and unlock again. If it relocks, run `focus` again and do not touch other windows.
- The setup keypad buttons have no `data-id`. Use role + name, scoped to `[data-id=man-thiet-lap-pin]`. The unlock keypad uses `phim-0` … `phim-9`. On the desktop, unlock needs the `nut-mo-khoa` click; it does not submit after 6 digits. The phone shell unlocks on the sixth digit ([phone-shell.md](./phone-shell.md)).
- The first 5 wrong PINs cost nothing. From the 5th on, a wait starts at 30 seconds and doubles (`Vui lòng đợi … giây`). It survives a restart (`pin_attempt`). Use a fresh instance rather than waiting it out.
- `ciphertext` is a BLOB. Test for plain text with `instr(cast(ciphertext as text), '…')`.
- The device secret sits in Windows Credential Manager under the debug test service name. A fresh data folder makes a new secret each run.
  Old test entries are not removed by `verify.ps1 stop`. Delete them by hand in Credential Manager if they pile up.
