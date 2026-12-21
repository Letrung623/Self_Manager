# Phone shell

The phone layout of the same app: a header, four bottom tabs (Hôm nay, Pomodoro,
Lịch, Thêm) and bottom sheets in place of dialogs. It is what Android shows. On
the desktop debug build it can be switched on for testing, so most of it can be
driven without a phone.

## Sub-features

- `ph-shell` shows the phone frame and bottom tabs in place of the sidebar.
- `ph-add` quick-adds a task on Hôm nay; it waits in the `chờ xếp` chip row.
- `ph-move` taps a waiting chip, picks a board and a due date in the sheet `Xếp vào ô nào?`.
- `ph-swipe` swipes the board left or right to the next or previous board.
- `ph-drag` drags a waiting chip onto a board tab or the open board; Quan trọng and Không QT ask for a due date, Deadline and Nhờ người move at once.
- `ph-tabs` switches to Lịch, Thêm and Pomodoro.
- `ph-diary-auto` unlocks the diary on the sixth PIN digit, with no `Mở khóa` press.

## How to get to it (user POV)

- On Android the app always opens in the phone shell.
- On the desktop debug build started by `verify.ps1`, set `localStorage` `sm-mobile` to `1` and reload.
  This works only while the page comes from the Vite dev server; a bundled build ignores it.
- Tabs: `[data-id=tab-hom-nay]`, `tab-pomodoro`, `tab-lich`, `tab-them`. They are buttons with `aria-current=page`, not `role=tab`.
- Thêm lists `[data-id=di-muc-tieu]`, `di-lo-trinh`, `di-nhat-ky`, `di-cai-dat`. Each opens the desktop page inside the phone frame.

## Driving it with playwright-cli

Preconditions:

- Fresh instance from `verify.ps1 start`, doctor all `ok`, welcome dialog closed.
- `playwright-cli -s=a localstorage-set sm-mobile 1`, then `playwright-cli -s=a reload`.
  Result: `[data-id=khung-dien-thoai]` and `[data-id=thanh-tab]` exist and `[data-id=thanh-ben]` does not.
- On a phone: `scripts/android.ps1 attach` and use session `phone` instead (see SKILL.md, Android).

- **Add.** Click `[data-id=tab-hom-nay]`, fill `[data-id=o-nhap-nhanh]` with `Nộp báo cáo điện thoại`, click `[data-id=nut-them-nhanh]`.
  Result: toast `Đã thêm vào chờ xếp` and a chip `[data-id=cho-xep-<task id>]` in `[data-id=ds-cho-xep]`.
- **Move.** Read the chip's id with `eval`, click it.
  Result: `[data-id=sheet-chuyen-o]` opens with `Xếp vào ô nào?`; `[data-id=s-gio]` is `21:00`.
  Click `[data-id=s-o-quan-trong]`, fill `[data-id=s-ngay]` with `2026-12-30`, click `[data-id=s-luu]`.
  Result: under `[data-id=tab-o-quan-trong]` the row reads `Nộp báo cáo điện thoại ⏰ 30/12 21:00`.
  `verify.ps1 db "select title, quadrant, due_at from task where title like 'Nộp%'"` returns `important`, `1798639200000`.
- **Swipe.** With the mouse: `mouse.down` near the right edge of `[data-id=khu-ma-tran]`, move 250 px left in steps, `mouse.up` (in `playwright-cli run-code`). On a phone: `adb shell input swipe <x1> <y> <x2> <y> 250` in screen pixels (CSS px × `devicePixelRatio`).
  Result: the selected `[data-id^=tab-o-]` moves one board to the right; a right swipe moves it back. No task opens.
- **Drag.** Same pointer moves from the centre of a `cho-xep-<id>` chip to the centre of `[data-id=tab-o-nho]` (phone: `input swipe … 900`).
  Result: during the move `[data-id=bong-keo]` shows the title; after the drop the task is `delegated` and the board shows Nhờ người.
  Dropped on `tab-o-quan-trong` or `tab-o-khong-qt` instead, the sheet `Xếp vào ô nào?` opens with that board pressed and `21:00`; nothing moves until `s-luu`.
- **Tabs.** Click `tab-lich`, `tab-them`, `tab-pomodoro`. Each shows `[data-id=trang-lich]`, `trang-them`, `trang-pomodoro`.
- **Diary on the sixth digit.** With a diary PIN set, open `tab-them` → `di-nhat-ky` and click `[data-id=phim-1]` … `phim-6`.
  Result: `[data-id=o-viet-nhat-ky]` appears with no `nut-mo-khoa` click.
- **Proof.** Snapshot `[data-id=trang-hom-nay]` into `target/verify-evidence/phone-shell/` and save the `task` row.

## Gotchas

- Gesture targets are found with `elementFromPoint`, so drive drags with real pointer moves (playwright mouse or adb), not `dispatchEvent`.
- Read the phone database with `adb exec-out run-as … cat selfmanager.db` and the `-wal` file too; `adb shell` mangles binary output.
- `sm-mobile` stays in that instance's `localStorage`. Start a fresh instance for desktop checks afterwards.
- Board tabs are `tab-o-deadline`, `tab-o-quan-trong`, `tab-o-khong-qt`, `tab-o-nho`; the sheet's board buttons are `s-o-…` with `aria-pressed`.
- A due date 3 days away or less goes to Deadline with a toast, as on the desktop. `s-loi` shows `Ô này bắt buộc có hạn chót` when Quan trọng or Không QT has no date.
- After pairing, the other device's diary syncs in, so Thêm → Nhật ký can open on the lock screen even on a fresh instance.
- Android-only parts are not reachable on the desktop: the native QR scanner (`[data-id=qr-quet-lai]` to scan again), scheduled Pomodoro notifications and the Keystore secret store. Prove them on the emulator or a phone.
