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

- A **fresh** instance `a` (`verify.ps1 start`), doctor all `ok`, welcome dialog closed, Diary page open.
- Run every diary step within 60 seconds of `start`. After that the app relocks the diary about a second after each unlock (see Gotchas). The whole recipe below takes about 35 seconds.
- `[data-id=man-thiet-lap-pin]` shows the heading `Đặt mã PIN Nhật ký`.

- **Set the PIN.** Press 1 2 3 4 5 6 twice with `playwright-cli -s=a click '[data-id=man-thiet-lap-pin] >> role=button[name="1"]'` (one call per digit).
  Then run `playwright-cli -s=a click 'role=button[name="Xác nhận tạo PIN"]'`.
  Result: the heading `Mã khôi phục của bạn` appears with the code (`.ma-khoi-phuc`). Save it to the evidence folder, then choose `Tôi đã chép lại`.
  The page then opens on today's page with `[data-id=o-viet-nhat-ky]`: setup leaves the diary open. The lock screen shows here only if the background lock has already fired, which means the 60 seconds are over.
- **Write.** Run `playwright-cli -s=a fill '[data-id=o-viet-nhat-ky]' 'Hôm nay test verify'`, then wait 2 seconds for the autosave.
  Result: `verify.ps1 db "select date, length(ciphertext) as bytes, instr(cast(ciphertext as text),'verify')>0 as plain from diary_entry"` returns `bytes` > 0 and `plain: 0`.
- **Lock.** Run `playwright-cli -s=a click '[data-id=nut-khoa-lai]'`.
  Result: the heading `Nhật ký đang khóa` shows and the page text is gone from the tree.
- **Unlock.** Click `[data-id=phim-1]` through `[data-id=phim-6]`, then `[data-id=nut-mo-khoa]`. `eval "document.querySelector('[data-id=o-viet-nhat-ky]').value"` returns `Hôm nay test verify`.
- **Proof.** Snapshot the locked and the unlocked screens and save the DB row to `target/verify-evidence/diary/`.

## Gotchas

- The app locks the diary once its window has been "not focused" for 60 seconds, then relocks about a second after each unlock. There is no error and no failed attempt is recorded: the lock screen just comes back. Each fresh `start` gives a 60-second window, so do the diary steps first and quickly.
- `verify.ps1 focus` does not keep the diary open. Proven 2026-12-22: with the window in front for Windows and `document.hasFocus()` true, the diary still relocked (`ULLLL…` when sampled every 250 ms after `Mở khóa`). The app counts the window as focused only while the outer window itself has keyboard focus, and the page content takes it. Reported to the owner as a product bug. A real user who keeps typing in the diary may hit it too, so do not paper over it here.
- A diary drive that relocks or half-finishes a PIN leaves an unknown state. Start a fresh instance rather than clicking on.
- The setup keypad buttons have no `data-id`. Use role + name, scoped to `[data-id=man-thiet-lap-pin]`. The unlock keypad uses `phim-0` … `phim-9`. On the desktop, unlock needs the `nut-mo-khoa` click; it does not submit after 6 digits. The phone shell unlocks on the sixth digit ([phone-shell.md](./phone-shell.md)).
- The first 5 wrong PINs cost nothing. From the 5th on, a wait starts at 30 seconds and doubles (`Vui lòng đợi … giây`). It survives a restart (`pin_attempt`). Use a fresh instance rather than waiting it out.
- `ciphertext` is a BLOB. Test for plain text with `instr(cast(ciphertext as text), '…')`.
- The device secret sits in Windows Credential Manager under the debug test service name. A fresh data folder makes a new secret each run.
  Old test entries are not removed by `verify.ps1 stop`. Delete them by hand in Credential Manager if they pile up.
