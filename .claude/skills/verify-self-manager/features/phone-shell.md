# Phone shell

The phone layout of the same app: a header, five bottom tabs (Actually Output, Pomodoro,
Lịch, Ghi chú, Thêm) and bottom sheets in place of dialogs. It is what Android shows. On
the desktop debug build it can be switched on for testing, so most of it can be
driven without a phone.

## Sub-features

- `ph-shell` shows the phone frame and bottom tabs in place of the sidebar.
- `ph-add` quick-adds a task on Actually Output; it waits in the `chờ xếp` chip row.
- `ph-move` taps a waiting chip, picks a board and a due date in the sheet `Xếp vào ô nào?`.
- `ph-swipe` swipes the board left or right to the next or previous board; a left swipe on the last board opens Pomodoro.
- `ph-drag` drags a waiting chip as soon as the finger moves (no hold) onto the open board or a tab. A tab under the finger opens its board after 0.25 s with the task already in the list, and moving up or down picks its place in the same drag. Quan trọng and Không QT ask for a due date when the task has none or one 3 days away or less; Deadline and Nhờ người move at once.
- `ph-task` opens `Chi tiết việc` from a row (`mo-viec-<id>`), moves it with `⋯` (`nut-chuyen-<id>`), and restores a done one (`nut-da-xong`, `nut-hoan-<id>`).
- `ph-hold` holds a task in the matrix for 0.4 s (it gets `.nhac-len`), then drags it like a chip. The left or right side of the board opens the next board; near the top or bottom the page scrolls. Let go outside the board, the task goes back.
- `ph-keep` offers `Hủy` (`[data-id=nut-thong-bao]`) for 5 s in the toast that says a task went to Deadline because it is due within 3 days. It keeps the task in the board the user chose. It appears after a drop, the move sheet and `Chi tiết việc`, not when a date just comes near.
- `ph-order` holds a row (`viec-<id>`) and drags it to reorder a board; the other rows slide aside and the gap is the task's own dashed row (`.viec.dang-keo`); `ph-delete` uses `s-xoa` in the move sheet, `ct-xoa` in `Chi tiết việc` or `nut-xoa-<id>` in the done list, each after a confirm.
- `ph-swipe-tabs` swipes outside the board to change tab (the mouse works); `ph-pull` pulls a sheet down to close it and needs real touches: CDP `Input.dispatchTouchEvent`, not the mouse.
- `ph-tabs` switches to Lịch, Ghi chú, Thêm and Pomodoro; `chip-dem-pomo` in the header opens Pomodoro, and `nut-ve-them` leaves a page opened from Thêm.
- `ph-diary-auto` unlocks the diary on the sixth PIN digit, with no `Mở khóa` press.
- `ph-widget` (Android only) two task widgets on the home screen (the note widgets are in [notes.md](./notes.md)): `Actually Output · 4 ô` (4x2, all boards) and `Actually Output · từng ô` (2x2, one board, `‹` `›` cycle it).
- `ph-bg-sync` (Android only) `Đồng bộ cả khi tắt màn hình`, Thêm → Cài đặt → `[data-id=cd-cong-tac-dong-bo-nen]`, off by default. On, it runs the foreground service `SyncService` so sync keeps going with the screen off. Hidden on the desktop.
- `ph-update` (Android only) self-updates from the latest GitHub release; Thêm → Cài đặt → `[data-id=cd-cong-tac-cap-nhat]`. The Windows app updates differently, see [app-update.md](./app-update.md).

## How to get to it (user POV)

- On Android the app always opens in the phone shell.
- On the desktop debug build started by `verify.ps1`, set `localStorage` `sm-mobile` to `1` and reload.
  This works only while the page comes from the Vite dev server; a bundled build ignores it.
- Tabs: `[data-id=tab-hom-nay]`, `tab-pomodoro`, `tab-lich`, `tab-ghi-chu`, `tab-them`. They are buttons with `aria-current=page`, not `role=tab`.
- Thêm lists `[data-id=di-muc-tieu]`, `di-lo-trinh`, `di-nhat-ky`, `di-cai-dat`. Each opens the desktop page inside the phone frame.

## Driving it with playwright-cli

Preconditions:

- Fresh instance from `verify.ps1 start`, doctor all `ok`, welcome dialog closed.
- `playwright-cli -s=a localstorage-set sm-mobile 1`, then `playwright-cli -s=a reload`.
  Result: `[data-id=khung-dien-thoai]`, `[data-id=thanh-tab]` and the header logo `[data-id=logo]` exist and `[data-id=thanh-ben]` does not.
- On a phone: `scripts/android.ps1 attach` and use session `phone` instead (see SKILL.md, Android).

- **Add.** Click `[data-id=tab-hom-nay]`, fill `[data-id=o-nhap-nhanh]` with `Nộp báo cáo điện thoại`, click `[data-id=nut-them-nhanh]`.
  Result: toast `Đã thêm vào chờ xếp` and a chip `[data-id=cho-xep-<task id>]` in `[data-id=ds-cho-xep]`.
- **Move.** Read the id of the chip whose text is the new title with `eval` (an instance used for other features may hold more chips), click it.
  Result: `[data-id=sheet-chuyen-o]` opens with `Xếp vào ô nào?`; `[data-id=s-gio]` is `21:00`.
  Click `[data-id=s-o-quan-trong]`, fill `[data-id=s-ngay]` with `2027-12-15`, click `[data-id=s-luu]`.
  Result: under `[data-id=tab-o-quan-trong]` the row reads `Nộp báo cáo điện thoại ⏰ 15/12 21:00`.
  `verify.ps1 db "select title, quadrant, due_at from task where title like 'Nộp%'"` returns `important`, `1828879200000`.
- **Swipe.** With the mouse: `mouse.down` near the right edge of `[data-id=khu-ma-tran]`, move 250 px left in steps, `mouse.up` (in `playwright-cli run-code`). On a phone: `adb shell input swipe <x1> <y> <x2> <y> 250` in screen pixels (CSS px × `devicePixelRatio`).
  Read the area's box again before each swipe: its height changes with the board.
  Result: the selected `[data-id^=tab-o-]` moves one board to the right; a right swipe moves it back. No task opens.
- **Drag.** With real touches (CDP `Input.dispatchTouchEvent`), press a `cho-xep-<id>` chip and move it at once to the centre of `[data-id=tab-o-nho]` (phone: `input draganddrop … 1500`). For a row in the matrix, wait 550 ms before moving.
  Result: during the move `[data-id=bong-keo]` shows the title. After a rest on the tab, `[data-id=ds-viec]` shows that board with the task in it. After the drop the task is `delegated`, with the toast `Đã xếp vào ô Nhờ người khác`.
  Move down the list before letting go: the rows make room, and the place shown is the one stored (`select title from task where quadrant='…' order by position`). A drop on the tab itself lands first.
  In Quan trọng or Không QT the sheet `Xếp vào ô nào?` opens with that board pressed and `21:00`; nothing is saved until `s-luu`. `s-huy` puts the task back where it was.
- **Keep.** Drop a chip in Quan trọng, fill `[data-id=s-ngay]` with tomorrow, click `s-luu`, then `[data-id=nut-thong-bao]`, all in one `run-code`: the button is gone after 5 s.
  Result: toast `Đã giữ việc ở ô Quan trọng`; the row has `quadrant` and `auto_pushed_from` both `important`, and shows no `↪ tự đẩy từ`. Without the click it is `deadline` with `auto_pushed_from: important`.
- **Task row.** Under `tab-o-nho`, click `[data-id=mo-viec-<id>]`: `[data-id=sheet-chi-tiet-viec]` opens and Escape closes it. Click `[data-id=nut-chuyen-<id>]`, then `s-o-deadline` and `s-luu` (no date needed). Under `tab-o-deadline`, click `[data-id=nut-xong-<id>]`, `[data-id=nut-da-xong]`, then `[data-id=nut-hoan-<id>]`.
  Result: the row has `quadrant: "deadline"` and `completed_at: null` again.
- **Edit.** Click `[data-id=mo-viec-<id>]`, fill `[data-id=ct-ghi-chu]` and click `[data-id=ct-luu]`. The sheet closes and the row has the note.
- **Tabs.** Click `tab-lich`, `tab-ghi-chu`, `tab-them`, `tab-pomodoro`. Each shows `[data-id=trang-lich]`, `khung-ghi-chu`, `trang-them`, `trang-pomodoro`.
- **Diary on the sixth digit.** Needs a fresh instance, and the first 60 seconds after `start` or the window in front (see the Diary gotchas). Set the PIN on the desktop layout, lock, then switch to the phone layout. Open `tab-them` → `di-nhat-ky` and click `[data-id=phim-1]` … `phim-6`.
  Result: `[data-id=o-viet-nhat-ky]` appears with no `nut-mo-khoa` click.
- **Proof.** Snapshot `[data-id=trang-hom-nay]` into `target/verify-evidence/phone-shell/` and save the `task` row.

## Gotchas

- Drags are tracked by the pointer's position over the board and its tabs (`data-board`), so drive them with real pointer moves (touch, playwright mouse or adb), not `dispatchEvent`.
- Read the phone database with `adb exec-out run-as … cat selfmanager.db` and the `-wal` file too; `adb shell` mangles binary output.
- On a fresh phone shell the welcome is a sheet, `[data-id=sheet-chao-mung]`; close it with `[data-id=nut-bo-qua-chao]`.
- The phone has its own look at Thêm → Cài đặt → `[data-id=cd-giao-dien-phone]` ([theme.md](./theme.md)).
- `sm-mobile` stays in that instance's `localStorage`. Start a fresh instance for desktop checks afterwards.
- Board tabs are `tab-o-deadline`, `tab-o-quan-trong`, `tab-o-khong-qt`, `tab-o-nho`. Unlike the bottom tabs they are `role=tab` inside a `role=tablist`, and "selected" means `aria-selected=true`. The sheet's board buttons are `s-o-…` with `aria-pressed`.
- When picking a `cho-xep-<id>` chip by selector, scope it by its text: tasks left in the inbox from desktop steps also appear as chips, and the first `[data-id^=cho-xep-]` may be one of them.
- A due date 3 days away or less goes to Deadline with a toast, as on the desktop; here the toast also offers `Hủy` (`ph-keep`). `s-loi` shows `Ô này bắt buộc có hạn chót` when Quan trọng or Không QT has no date.
- After pairing, the other device's diary syncs in, so Thêm → Nhật ký can open on the lock screen even on a fresh instance.
- Android-only parts are not reachable on the desktop: the native QR scanner (`[data-id=qr-quet-lai]` to scan again), scheduled Pomodoro notifications and the Keystore secret store. Prove them on the emulator or a phone.
- Self-update (`ph-update`) on the emulator: serve a folder holding `android-latest.json` (`{version, apk_url, sha256}`) and a higher-version debug APK with `python -I -m http.server 8765 --bind 127.0.0.1`, run `adb reverse tcp:8765 tcp:8765`, and build the older APK with `$env:SM_UPDATE_MANIFEST_URL='http://127.0.0.1:8765/android-latest.json'; ./scripts/android.ps1 build -Version 0.1.0`. Use `127.0.0.1`, not `10.0.2.2`: Android 17 blocks apps from local-network addresses and the fetch times out. Only debug builds accept these http hosts.
- Auto-update is off on a fresh install and asks nothing at first launch. Turning `cd-cong-tac-cap-nhat` on opens "Install unknown apps": Back without allowing → stays `off` with `cd-cap-nhat-loi`; allow → `app_meta.auto_update = on` and a check runs at once, but only on an unmetered network (Wi-Fi); otherwise `auto_update_last` stays unwritten. The result is in `app_meta.auto_update_last` (`installing 0.1.1`, `up to date (…)` or `error: …`); later checks run at app start and on return to the app, at most once per 24h (`auto_update_checked_at`); a check that could not fetch the manifest does not count.
- Google Play Protect shows "App scan recommended" before installing a sideloaded update. Open "More details" → "Install without scanning"; do not send the APK to Google. Then `dumpsys package app.selfmanager.android | grep versionName` shows the new version.
- The Move step's date `2027-01-15` lands in Deadline (with a toast) from 2027-01-12 on, because 3 days or less goes to Deadline. Pick a date at least 4 days ahead. `due_at` is in UTC; `1800021600000` is 15/01 21:00 in UTC+7.
- A swipe needs at least 50 px, mostly sideways (horizontal ≥ 1.5 × vertical). In the matrix a drag starts after a still hold of 0.4 s; moving 8 px earlier makes it a scroll, and held and let go opens nothing. On a waiting chip 8 px starts the drag, so the page cannot be scrolled from a chip. Drive holds with CDP `Input.dispatchTouchEvent`, because only real touches can scroll the page.

## Widgets and background sync (Android)

Native screens: read them with `adb exec-out uiautomator dump /dev/tty` and tap node centres (see SKILL.md, Android).

- **Providers registered.** `adb shell dumpsys appwidget | grep selfmanager` lists `MatrixWidgetLarge` and `MatrixWidgetSmall`; placed widgets show under `Widgets:` with `provider=…selfmanager…`.
- **Add a widget.** `adb shell input keyevent HOME`, long-press an empty spot (`adb shell input swipe 540 900 540 900 1500`), tap `Widgets`, tap `Search`, `adb shell input text Self`, tap the `Self Manager` row, tap a preview, then tap `Add Actually Output · … widget`.
  Result: the widget shows `Actually Output`, the date (`Thứ Ba, 22/12`, large only), each board's count and first three open titles, `+N việc`, and the footer `⏱ n/4 phiên` and `Đồng bộ HH:MM` (small widget: `⏱ n/4` and `↻ HH:MM`; `Chưa đồng bộ` when never synced). Prove with `adb exec-out screencap -p`.
- **Cycle.** On the small widget, tap `›` / `‹`; `uiautomator dump` shows the `label` node go `Deadline · n` → `Quan trọng · n` → `Không quan trọng lắm · n` → `Nhờ người · n` → `Deadline · n`. The index is kept per widget.
- **Live data.** Add and move a task in the app (Add, Move above), press Home: within a second the widget shows it. A sync merge redraws it too.
- **Tap.** The task area opens `MainActivity` (`dumpsys activity activities | grep topResumed`).
- **Background sync switch.** Turn `cd-cong-tac-dong-bo-nen` on.
  Result: `app_meta.background_sync = on`; `dumpsys activity services app.selfmanager.android` lists `.SyncService` with `isForeground=true … types=0x40000000` (specialUse); `dumpsys power` holds `PARTIAL_WAKE_LOCK 'SelfManager:sync'`; `dumpsys wifi` lists `WifiLock{SelfManager:sync`; the notification `Self Manager đang đồng bộ` is posted. Off: the service and both locks are gone, `background_sync = off`. With it on, the service also starts at each app launch.
- **Battery exemption.** With the switch on and no paired device, nothing more shows. Turning the switch on while paired, or pairing while it is on, opens Android's `RequestIgnoreBatteryOptimizations` dialog (`dumpsys window | grep mCurrentFocus`). After Allow, `dumpsys deviceidle whitelist` lists `app.selfmanager.android`.
- **Sync with the screen off.** Needs a paired desktop instance (below). `adb shell dumpsys battery unplug`, `adb shell input keyevent POWER`, `adb shell dumpsys deviceidle force-idle`, then add a task on the desktop.
  Result with the switch on: the phone database has the task within about 5 s (`mScreenOn=false mState=IDLE`). With it off it does not arrive until the screen is back on. Afterwards: `dumpsys deviceidle unforce`, `dumpsys battery reset`, `input keyevent WAKEUP`.

### Pairing the emulator with a desktop instance

A QR code on the desktop screen cannot be scanned by the emulator, so pairing goes through the app's own `pair_accept`. Android 17 also blocks LAN addresses until the nearby-devices permission is allowed: on the phone press `[data-id=cd-quet-qr]` or, when already paired, `[data-id=cd-dong-bo-ngay]`, and tap Allow in the system dialog (`uiautomator dump`, `permission_allow_button`):

1. `verify.ps1 start`, close the welcome dialog, Settings → `cd-hien-qr`.
2. Decode the code in the desktop page: `playwright-cli -s=a run-code` with a function that serialises `[data-id=o-ma-qr-lon] svg` to an image and passes it to `readQr` from `/src/lib/qr.ts`. The result is the JSON payload with `port`.
3. Keep the payload as it is: with the permission the emulator reaches the desktop's LAN address. Without it, use `adb reverse tcp:<port> tcp:<port>` and replace `addresses` with `["127.0.0.1"]`.
4. On the phone session: `eval "window.__TAURI_INTERNALS__.invoke('pair_accept',{input:{qr:<payload string>}})"`. Result: `state: paired`; the phone's tasks appear in the desktop `task` table.

Read the phone database with `adb exec-out run-as app.selfmanager.android cat selfmanager.db` and `selfmanager.db-wal` into one folder and open it with Python `sqlite3` (debug builds only).

### Release-like APK

R8 only runs in release builds. Build `tauri android build --apk --target x86_64` without `SM_KEYSTORE` (unsigned), then sign with the debug key: `cmd /c "apksigner sign --ks %USERPROFILE%\.android\debug.keystore --ks-pass pass:android --out <signed.apk> <unsigned.apk> 2>&1"` (apksigner is in `build-tools\<version>`). Same key as the debug APK, so `adb install -r` keeps the data and the pairing. The WebView is not debuggable: drive it with `uiautomator dump` and taps; `run-as` does not work.
