# App update (Windows)

The Windows app looks for a newer signed release at every start and once a day (an hour after a failed check), and downloads
it in the background. A small notice then offers it. Nothing is installed until the user
chooses `Cập nhật`; the app then closes, updates and opens again with its data. For the
Android self-update see [phone-shell.md](./phone-shell.md).

## Sub-features

- `upd-notice` shows `Đã có bản <x.y.z>` in the bottom right corner once the download is done. It hides by itself after 15 seconds (hover or focus holds it) and comes back at the next start.
- `upd-later` closes the notice with `Để sau`.
- `upd-hold` keeps the notice away while Pomodoro runs or the welcome dialog is open, and refuses an install from Settings while Pomodoro runs.
- `upd-settings` shows the running version, `Kiểm tra ngay`, and `Cập nhật` when a version is ready.
- `upd-off` turns checks and the notice off. The switch is on by default.
- `upd-install` runs the installer. See the warning below.

## How to get to it (user POV)

- The notice `[data-id=bao-ban-moi]` appears on any page, with `[data-id=nut-cap-nhat]` and `[data-id=nut-de-sau]`.
- Settings (`[data-id=menu-cai-dat]`), section `Cập nhật ứng dụng` (`[data-id=cd-cap-nhat]`): switch `[data-id=cd-cong-tac-cap-nhat]`, then `[data-id=cd-kiem-tra-ban-moi]` or `[data-id=cd-cai-ban-moi]`.

## Driving it with playwright-cli

**Warning.** The files below are the real release, so an install would replace the Self Manager
the user has installed. Never choose `Cập nhật` while `<data folder>/updates/` holds a file.

Preconditions:

- No other debug instance is running: the app is built again with a test configuration.
- `target/vm-update/` holds the installer of the latest release and its `windows-latest.json`
  (`gh release download --pattern '*setup.exe' --pattern windows-latest.json --dir target/vm-update`).
  In the JSON, change only `url` to `http://127.0.0.1:8971/<installer file name>`. The signature stays valid.
- Serve it in the background: `python -I -m http.server 8971 --bind 127.0.0.1 --directory target/vm-update`. Keep its pid.
- Start the app as an older version that looks there (bash, `V` from SKILL.md), then doctor all `ok`:

  ```bash
  # any version below the served one; the release before it is the closest to a real update
  export TAURI_CONFIG='{"version":"0.0.1","plugins":{"updater":{"endpoints":["http://127.0.0.1:8971/windows-latest.json"]}}}'
  V start -Name u -Port 9666; unset TAURI_CONFIG
  ```

- **Notice.** With the welcome dialog open there is no `[data-id=bao-ban-moi]`. Close it with `Bỏ qua`.
  Result: the notice reads `Đã có bản <x.y.z>`, `Cập nhật`, `Để sau`, and is gone after about 15 seconds. `<data folder>/updates/update-<x.y.z>.exe` has the same SHA-256 as the served installer.
- **Later.** `playwright-cli -s=u reload` brings the notice back, as a new start does. Click `[data-id=nut-de-sau]`; it is gone at once.
- **Settings.** Section `cd-cap-nhat` reads `Đang dùng bản 0.0.1.` and `Đã có bản <x.y.z>`, with `[data-id=cd-cai-ban-moi]`.
- **Take the installer away.** Delete `<data folder>/updates/update-<x.y.z>.exe` and check that the folder is empty. From here `Cập nhật` cannot install anything. Do not turn the switch on again: that downloads it again. `Kiểm tra ngay` is not shown while a version is ready.
- **Hold.** Open `[data-id=menu-pomodoro]`, start the timer (`[data-id=nut-chay]`) and reload: no notice. In Settings click `[data-id=cd-cai-ban-moi]`.
  Result: toast `Pomodoro đang chạy. Bạn đợi hết giờ hoặc tạm dừng rồi cập nhật nhé.` Pause the timer and the notice shows.
- **Missing file.** With the timer paused, click `[data-id=cd-cai-ban-moi]`.
  Result: toast `Không mở được bản cập nhật đã tải: …`, and the app stays open.
- **Off.** Click the switch and reload. No notice; `verify.ps1 db -Name u "select value from app_meta where key='auto_update'"` returns `off`.
- **Proof.** A screenshot of the notice and the section text in `target/verify-evidence/app-update/`.
- **Clean up.** `verify.ps1 stop -Name u` and stop the server by its pid. The next plain `start` builds the normal app again.

## Gotchas

- Off stops the automatic check and the notice, not `Kiểm tra ngay`, which still downloads a newer version.
- A normal debug build has no `[data-id=cd-cap-nhat]` section and never checks: debug builds update only from `http://127.0.0.1:`.
- `upd-install` cannot be proven on this instance. It needs an installer with its own product name, identifier and update key, so that it cannot touch the installed app.
- The app also saves a copy of its data before installing; see [data-copies.md](./data-copies.md).
