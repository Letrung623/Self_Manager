# Diary

A private daily journal behind a 6-digit PIN. Pages are encrypted on disk. The
first visit sets the PIN and shows a recovery code. Today's page saves itself
while the user types. The diary locks itself when the window has been in the
background for about a minute, and whenever the user leaves the Diary page.

## Sub-features

- `diary-setup` sets a 6-digit PIN twice, confirms it, and shows the recovery code.
- `diary-write` writes today's page; it autosaves about 1 second after typing stops.
- `diary-lock` locks the diary with `🔒 Khóa lại`.
- `diary-unlock` unlocks with the PIN keypad and `Mở khóa`.
- `diary-at-rest` keeps the stored page unreadable in the database.
- `diary-wrong-pin` refuses a wrong PIN with `Sai mã PIN` and counts it in `pin_attempt`.
- `diary-recover` unlocks with the recovery code and sets a new PIN (`Quên PIN? Dùng mã khôi phục`).
- `diary-leave-locks` locks the diary when another page is opened from the sidebar.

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
  Result: setup leaves the diary **unlocked**, and today's page `[data-id=o-viet-nhat-ky]` (`Hôm nay thế nào?`) appears straight away.
  `verify.ps1 db "select status, pin_wrap is not null as pw, recovery_wrap is not null as rw from diary_key"` returns `active`, `1`, `1`.
  If the lock screen shows here instead, the window lost focus (see Gotchas).
- **Write.** Run `playwright-cli -s=a fill '[data-id=o-viet-nhat-ky]' 'Hôm nay test verify'`, then wait 2 seconds for the autosave.
  Result: `verify.ps1 db "select date, length(ciphertext) as bytes, instr(cast(ciphertext as text),'verify')>0 as plain from diary_entry"` returns `bytes` > 0 and `plain: 0`.
- **Lock.** Run `playwright-cli -s=a click '[data-id=nut-khoa-lai]'`.
  Result: the lock screen `[data-id=trang-nhat-ky-khoa]` (`Nhật ký đang khóa`) replaces `[data-id=trang-nhat-ky]`, and the page text is gone from the tree.
- **Wrong PIN.** Click `[data-id=phim-0]` six times, then `[data-id=nut-mo-khoa]`.
  Result: `Sai mã PIN` shows; `verify.ps1 db "select kind, failures from pin_attempt"` returns `pin` with `failures: 1`.
- **Unlock.** Click `[data-id=phim-1]` through `[data-id=phim-6]`, then `[data-id=nut-mo-khoa]`.
  Result: `eval "document.querySelector('[data-id=o-viet-nhat-ky]').value"` returns `Hôm nay test verify`, and `pin_attempt` is back to `failures: 0`.
- **Leave locks.** Click `[data-id=menu-pomodoro]`, then `[data-id=menu-nhat-ky]`.
  Result: `[data-id=trang-nhat-ky-khoa]` shows. Leaving the page saves and locks; there is no need to press `Khóa lại`.
- **Recover.** On the lock screen click `[data-id=nut-quen-pin]`, fill `[data-id=o-nhap-ma-khoi-phuc]` with the saved code, fill `#kp-pin1` and `#kp-pin2` with a new PIN, then click `[data-id=kp-mo]`.
  Result: today's page opens with its text, and the new PIN unlocks from then on.
- **Proof.** Snapshot the locked and the unlocked screens and save the DB rows to `target/verify-evidence/diary/`.

## Gotchas

- The app locks the diary once its window has been out of focus for 60 seconds, and re-locks every second after that. A window driven over CDP is never focused, so unlocking appears to do nothing: the lock screen comes straight back, with no error and no failed attempt recorded.
  Run `verify.ps1 focus` before the diary steps, and do not click other windows while driving. `playwright-cli run-code "page.bringToFront()"` does not help.
- Without `focus`, unlocking works only in the first 60 seconds after `start`. After that the lock screen returns about a second after each unlock, even on an instance that was never focused.
- Intermittent product bug, seen once on 2026-12-21: after `focus`, the app still treated the window as in the background and relocked about a second after each unlock (`diary_locked` with `{"reason":"background"}`). A second run the same day, with `focus` and no other window clicked, kept the diary open through write, lock and unlock again. If it relocks, run `focus` again and do not touch other windows.
- The setup keypad buttons have no `data-id`. Use role + name, scoped to `[data-id=man-thiet-lap-pin]`. The unlock keypad uses `phim-0` … `phim-9`. On the desktop, unlock needs the `nut-mo-khoa` click; it does not submit after 6 digits. The phone shell unlocks on the sixth digit ([phone-shell.md](./phone-shell.md)).
- The first 4 wrong PINs cost nothing. The 5th starts a 30-second wait, and each later one doubles it, up to 1 hour (`Vui lòng đợi … giây trước khi thử lại.`). It survives a restart (`pin_attempt`, kind `pin`; recovery codes count separately under kind `recovery`). Use a fresh instance rather than waiting it out.
- Two lock timers exist: the core locks after 60 seconds without window focus, and the page itself saves and locks 55 seconds after a window `blur` event. A window that never had focus gets no `blur`, so only the core rule applies to it.
- Settings › `Bảo mật Nhật ký` holds `Đổi mã PIN` (`[data-id=cd-doi-pin]`) and a new recovery code (`[data-id=cd-tao-ma-khoi-phuc]`). Opening Settings from the Diary locks the diary first.
- `ciphertext` is a BLOB. Test for plain text with `instr(cast(ciphertext as text), '…')`.
- The device secret sits in Windows Credential Manager under the debug test service name. A fresh data folder makes a new secret each run.
  Old test entries are not removed by `verify.ps1 stop`. Delete them by hand in Credential Manager if they pile up.
