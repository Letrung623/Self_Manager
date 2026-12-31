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
- `diary-past` lists earlier pages (`[data-id=xem-lai-nay]`) and edits one (`nut-chinh-sua-ngay-cu`, `o-sua-ngay-cu`, `nut-luu-sua-cu`). A fresh instance has no earlier page, so the recipe seeds one.
- `diary-new-day` offers `Mở trang ngày mới (dd/mm/yyyy)` when midnight passes with a page open; it saves the open page first and stays on it when that fails.
- `diary-erase` starts over without the code: `XOA NHAT KY` typed in the recovery dialog erases every page and shows a new recovery code.
- `diary-unify` asks for both PINs when two paired devices each had a diary (`needs_unify`).
- `diary-leave-locks` locks the diary when another page is opened from the sidebar.

## How to get to it (user POV)

- Choose `Nhật ký` in the sidebar (`[data-id=menu-nhat-ky]`).

## Driving it with playwright-cli

Preconditions:

- A **fresh** instance `a` (`verify.ps1 start`), doctor all `ok`, welcome dialog closed, Diary page open.
- Run every diary step within 60 seconds of `start`, or bring the window in front with `verify.ps1 focus` and leave it there (see Gotchas). The recipe up to **Recover** fits in that time only when its clicks are batched in one `run-code` call.
- `[data-id=man-thiet-lap-pin]` shows the heading `Đặt mã PIN Nhật ký`.

- **Set the PIN.** Press 1 2 3 4 5 6 twice with `playwright-cli -s=a click '[data-id=man-thiet-lap-pin] >> role=button[name="1"]'` (one call per digit).
  Then run `playwright-cli -s=a click 'role=button[name="Xác nhận tạo PIN"]'`.
  Result: the heading `Mã khôi phục của bạn` appears with the code. Save it to the evidence folder, then choose `Tôi đã chép lại`.
  Result: setup leaves the diary **unlocked**, and today's page `[data-id=o-viet-nhat-ky]` (`Hôm nay thế nào?`) appears straight away.
  `verify.ps1 db "select status, pin_wrap is not null as pw, recovery_wrap is not null as rw from diary_key"` returns `active`, `1`, `1`.
  If the lock screen shows here instead, the background lock has fired: the window has not been in front for 60 seconds (see Gotchas).
- **Write.** Run `playwright-cli -s=a fill '[data-id=o-viet-nhat-ky]' 'Hôm nay test verify'`, then wait 2 seconds for the autosave.
  Result: `verify.ps1 db "select date, length(ciphertext) as bytes, instr(cast(ciphertext as text),'verify')>0 as plain from diary_entry"` returns `bytes` > 0 and `plain: 0`.
- **Lock.** Run `playwright-cli -s=a click '[data-id=nut-khoa-lai]'`.
  Result: the lock screen `[data-id=trang-nhat-ky-khoa]` (`Nhật ký đang khóa`) replaces `[data-id=trang-nhat-ky]`, and the page text is gone from the tree.
- **Wrong PIN.** Click `[data-id=phim-0]` six times, then `[data-id=nut-mo-khoa]`.
  Result: `Sai mã PIN` shows; `verify.ps1 db "select kind, failures from pin_attempt"` returns `pin` with `failures: 1` (and `recovery` with `0`).
- **Unlock.** Click `[data-id=phim-1]` through `[data-id=phim-6]`, then `[data-id=nut-mo-khoa]`.
  Result: `eval "document.querySelector('[data-id=o-viet-nhat-ky]').value"` returns `Hôm nay test verify`, and `pin_attempt` is back to `failures: 0`.
- **Past page.** While the diary is unlocked, seed the precondition with the app's own command: `playwright-cli -s=a eval "window.__TAURI_INTERNALS__.invoke('diary_save',{input:{date:'<an earlier yyyy-mm-dd>',text:'Trang cũ'}})"`. This is a precondition only, the one exception to the proof standards in SKILL.md. The list is read when the diary opens, so lock and unlock once.
  Result: `[data-id=xem-lai-nay]` lists `dd/mm/yyyy · <thứ> Trang cũ`. Click that button, then `[data-id=nut-chinh-sua-ngay-cu]`, fill `[data-id=o-sua-ngay-cu]`, and click `[data-id=nut-luu-sua-cu]`.
  The page and the list `[data-id=xem-lai-cu]` show the new text, and `diary_entry` has two rows, both with `plain: 0`. `[data-id=trang-nhat-ky-cu-ve-hom-nay]` goes back to today.
- **Leave locks.** Click `[data-id=menu-pomodoro]`, then `[data-id=menu-nhat-ky]`.
  Result: `[data-id=trang-nhat-ky-khoa]` shows. Leaving the page saves and locks; there is no need to press `Khóa lại`.
- **Recover.** On the lock screen click `[data-id=nut-quen-pin]`, fill `[data-id=o-nhap-ma-khoi-phuc]` with the saved code, fill `#kp-pin1` and `#kp-pin2` with a new PIN, then click `[data-id=kp-mo]`.
  Result: today's page opens with its text, and the new PIN unlocks from then on.
- **Proof.** Snapshot the locked and the unlocked screens and save the DB rows to `target/verify-evidence/diary/`.

## Gotchas

- The past list shows a page of lines at a time (`Xem thêm`). In a window of 900 px or less it is behind `[data-id=nut-xem-lai-nay]`.
- The app locks the diary once no window of the app has been in front for 60 seconds. From then on it relocks about a second after each unlock until the window is in front again. There is no error and no failed attempt is recorded: the lock screen just comes back. A window driven over CDP is usually behind others, so do the diary steps first and quickly, or use `focus`.
- To prove the lock: run `verify.ps1 focus`, unlock, and keep the window in front for over a minute; the diary stays open. Then bring another window in front: it locks 55 to 60 seconds later. Builds up to 0.4.2 locked it even in front.
- A diary drive that relocks or half-finishes a PIN leaves an unknown state. Start a fresh instance rather than clicking on.
- The setup keypad buttons have no `data-id`. Use role + name, scoped to `[data-id=man-thiet-lap-pin]`. The unlock keypad uses `phim-0` … `phim-9`. On the desktop, unlock needs the `nut-mo-khoa` click; it does not submit after 6 digits. The phone shell unlocks on the sixth digit ([phone-shell.md](./phone-shell.md)).
- The first 4 wrong PINs cost nothing. The 5th starts a 30-second wait, and each later one doubles it, up to 1 hour (`Vui lòng đợi … giây trước khi thử lại.`). It survives a restart (`pin_attempt`, kind `pin`; recovery codes count separately under kind `recovery`). Use a fresh instance rather than waiting it out.
- Two lock timers exist: the core locks after 60 seconds without a window of the app in front, and the page itself saves and locks 55 seconds after a window `blur` event. A window that never had focus gets no `blur`, so only the core rule applies to it.
- Settings › `Bảo mật Nhật ký` holds `Đổi mã PIN` (`[data-id=cd-doi-pin]`) and a new recovery code (`[data-id=cd-tao-ma-khoi-phuc]`). Opening Settings from the Diary locks the diary first.
- Reloading the page does not lock an open diary. Click `nut-khoa-lai` before a reload when the next step needs the lock screen.
- Setup, recovery and the phone's sixth digit fit in one 60-second window only when the clicks are batched in one `playwright-cli run-code --filename=<js inside the repo>` call; one call per click takes over a minute.
- `ciphertext` is a BLOB. Test for plain text with `instr(cast(ciphertext as text), '…')`.
- The device secret sits in Windows Credential Manager under the debug test service name. A fresh data folder makes a new secret each run.
  Old test entries are not removed by `verify.ps1 stop`. Delete them by hand in Credential Manager if they pile up.
