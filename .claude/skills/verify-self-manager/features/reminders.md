# Reminders

Notifications before timetable events (15 minutes, adjustable) and before deadlines (1 day and
1 hour), with a switch per kind. On Windows the app stays in the tray and starts with Windows so
that it can remind; on Android the system rings, also with the app closed.

## Sub-features

- `rem-settings` turns each kind on or off and changes the minutes.
- `rem-deadline` shows `Còn …: <task>` before a due time.
- `rem-event` shows `Sắp tới: <name>` before an event of the timetable in use.
- `rem-tray` keeps the app in the tray when its window is closed, and says so once.
- `rem-autostart` starts the app with Windows (release build only).
- `rem-android` rings with the app closed and after a restart of the phone.

## How to get to it (user POV)

- Cài đặt (`[data-id=menu-cai-dat]`), card `[data-id=cd-nhac-nho]`.
- Phone layout: Thêm → Cài đặt (`[data-id=tab-them]`, `[data-id=di-cai-dat]`).

## Driving it with playwright-cli

Preconditions: fresh instance `a`, doctor all `ok`, welcome dialog closed.

- **Defaults.** Open Cài đặt. `[data-id=cd-cong-tac-nhac-lich]`, `[data-id=cd-cong-tac-nhac-han]` and `[data-id=cd-cong-tac-chay-ngam]` are checked, `[data-id=cd-nhac-truoc-phut]` holds `15`.
- **Minutes.** `playwright-cli -s=a fill '[data-id=cd-nhac-truoc-phut]' '30'`, then `press Tab`.
  Result: toast `Đã lưu cài đặt`; `verify.ps1 db "select id, value from setting where id like 'remind%'"` returns `remind_events_minutes`, `30`.
  With `500` the toast reads `Thời gian báo trước phải từ 1 đến 180 phút` and the box goes back to `30`.
- **Switch.** `uncheck '[data-id=cd-cong-tac-nhac-lich]'`. The minutes box becomes disabled and `remind_events` is `false`. Turn it on again.
- **Deadline.** Add a task and drag it to Deadline, which asks no date. Set a due time 61 or 62 minutes from now in its detail dialog (`ct-han-ngay`, `ct-han-gio`; [Actually Output](./actually-output.md)). Wait two to three minutes.
  Result: a Windows notification `Còn 1 giờ: <title>` / `Hạn HH:MM hôm nay` (`ngày mai` past midnight), once.
- **Event.** A fresh instance has no timetable: make one by hand first ([Timetable import](./timetable-import.md)). In the timetable in use (`Mở lại` changes which one that is), add an event of 15 minutes or more for today that starts at the next 5-minute mark at least 17 minutes away (hours are selects in 5-minute steps, any hour of the day works), and set `[data-id=cd-nhac-truoc-phut]` to the minutes left minus two. The notification comes that many minutes before, once.
- **Tray.** Post `WM_CLOSE` to the instance's own window, or let the user press ✕.
  Result: the window is gone, `verify.ps1 doctor` still reports the app pid, and the first time a notification `Self Manager vẫn chạy ở khay` shows. With `[data-id=cd-cong-tac-chay-ngam]` off, the process ends instead, unless Pomodoro is running or a note window is open.
- **Started by Windows.** `verify.ps1 stop`, then `start -Data <data folder> -Hidden`.
  Result: `IsZoomed` is true for the main window. Read it before `focus`, which puts the window back to its normal size. Windows may leave it behind the window the user is working in. With `[data-id=cd-cong-tac-chay-ngam]` off it stays hidden. A plain `start` opens it at its normal size.
- **Proof.** ARIA snapshot of the card, the `setting` rows, `select key, value from app_meta where key in ('reminders_checked_at','run_in_background','background_notice_shown')`, and a screenshot of a notification, in `target/verify-evidence/reminders/`.

## On Android

- `adb shell dumpsys alarm | grep -A3 ReminderReceiver` lists the armed reminders. Changing a due time in the app changes them within a second.
- Close the app from the recent apps list (not `am force-stop`, which drops every alarm) and wait for a mark: the notification comes in the channel `Nhắc nhở`, and tapping it opens the app.
- After `adb reboot` and unlocking, the alarms are listed again without opening the app.

## Gotchas

- `rem-autostart` cannot be proven with the debug app: it never touches the registry. Use a separately named release build, never the user's installed app.
- `verify.ps1 stop` still ends an app that sits in the tray: it stops the recorded pid, not the window. `focus` fails while the main window is hidden, also with a note floating.
- Windows may have notifications turned off for all apps (`[data-id=cd-thong-bao-bi-tat]` shows then). Do not change the user's setting: the debug build also writes `notify: <title> | <body>` to `app.err.log` in the data folder.
- The app looks for due reminders once a minute, when the wall-clock minute changes.
- Nothing rings for a mark that passed before the task was made. A task due in 30 minutes has no reminder left.
