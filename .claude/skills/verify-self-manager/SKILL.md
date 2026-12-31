---
name: verify-self-manager
description: Launch, drive and prove behaviour in the Self Manager desktop app (Tauri + WebView2 on Windows) by reading its UI as a text accessibility tree with playwright-cli and checking the SQLite database. Use whenever a change must be shown working in the real app rather than only in tests, or to read the running UI cheaply instead of taking screenshots. Android steps use scripts/android.ps1 with the emulator or a phone over adb.
---

# Verify Self Manager

The user surface is the Windows desktop app: a Svelte UI inside WebView2,
calling a Rust core that writes `selfmanager.db` (SQLite). There is no CLI or
server. The Android build and the phone layout are covered at the end of this file.

You drive the WebView2 page over CDP (Chrome DevTools Protocol) with
`playwright-cli`. A snapshot is a YAML accessibility tree. It costs far fewer
tokens than a screenshot and can be searched with `find`.

All helper actions go through one script. Call it from PowerShell as
`./scripts/verify.ps1 …`. From bash, always send its output to a file and read
the file:

```bash
V(){ powershell -NoProfile -ExecutionPolicy Bypass -File scripts/verify.ps1 "$@" > target/verify.log 2>&1; local r=$?; cat target/verify.log; return $r; }
V start; V doctor; V db "select …"; V mcp calls.jsonl; V focus; V stop
```

Never pipe it (`| grep`, `| tail`). PowerShell 5.1 passes every open handle to
the processes it starts, so Vite, the app and the playwright daemon keep the
pipe open and the command never returns. Plain `./scripts/verify.ps1` from bash
fails because script execution is off on this machine. `-ExecutionPolicy Bypass`
applies to that one call only.

## Launch

```powershell
./scripts/verify.ps1 start                     # instance "a", CDP port 9222
./scripts/verify.ps1 start -Name b -Port 9333  # second instance, side by side
./scripts/verify.ps1 start -Data <folder> -Hidden  # after stop: same data again, as when Windows starts the app
```

`start` does the following:
- runs `npm ci` if `ui/node_modules` is missing, then `cargo build -p self_manager_app` (debug);
- starts Vite on port 1420 if nothing is serving it;
- starts the app with a **new empty data folder**: `%TEMP%\self-manager-verify\<name>\run-<time>`;
- attaches a playwright-cli session named after the instance.

The debug build reads `SELF_MANAGER_TEST_DIR` for its data folder and gives the
OS keyring a separate service name. It also skips the single-instance lock, so
two instances run side by side and real data is never touched. Release builds ignore all of this.

Ready means the script printed `READY instance=a pid=… port=9222 session=a`.
By then the page titled `Self Manager` has rendered its sidebar
(`[data-id=thanh-ben]`), or its bottom tabs (`thanh-tab`) when the data was left in the phone layout. A fresh data folder always opens the welcome dialog first.

`-Data` takes the folder an earlier `start` printed as `data:`; it refuses any other folder. `-Hidden`
passes `--hidden`, the mark of a start by Windows: the main window opens maximized, or stays in the tray
when `cd-cong-tac-chay-ngam` is off. Its page can be driven either way.

## Doctor

Run this first whenever anything looks off:

```powershell
./scripts/verify.ps1 doctor            # or: doctor -Name b
```

It is read-only. It prints `ok`/`FAIL` for five checks:
- the app pid is this repo's `target\debug\self_manager_app.exe`;
- the binary is newer than the newest Rust source (test-only `tests.rs` and `tests/` files are skipped, since cargo does not rebuild the app for them);
- the CDP port belongs to this instance's WebView2;
- the page is `Self Manager` on `http://localhost:1420/`;
- the database migrations all succeeded.

It exits 1 on any FAIL. If the binary is stale, `stop` and `start` again.

## Focus

```powershell
./scripts/verify.ps1 focus            # or: focus -Name b
```

`focus` brings this instance's main window, not a floating note, to the front (it checks the pid is
this repo's debug exe) and fails if Windows refuses. It changes which window is
in front on the desktop, so run it only when a step needs a window in front, and
do not click other windows while driving. Calling it on a window that is
already in front is safe.

The app locks the diary once none of its windows has been in front for 60
seconds, which is the usual state while driving over CDP. `focus` starts that
minute again, and the diary stays open for as long as the window stays in front.
Do the diary steps in the first 60 seconds after a fresh `start`, or run `focus`
first (see the Diary gotchas).

If a playwright command hangs right after a key event sent by the OS, the window
may be stuck in menu mode. The menu mode itself comes from an Alt tap, and
`focus` used to send one until 2026-12-22. One Escape key event from the OS gets
it out. Then doctor before driving on.

## Drive

```bash
playwright-cli -s=a snapshot                         # whole tree with refs (e12 …)
playwright-cli -s=a snapshot '[data-id=ma-tran]'     # one region only
playwright-cli -s=a find "Quan trọng"                # matching nodes with context
playwright-cli -s=a click '[data-id=nut-them-nhanh]'
playwright-cli -s=a fill '[data-id=o-nhap-nhanh]' 'Viết báo cáo'
playwright-cli -s=a press Enter
playwright-cli -s=a drag '[data-id=cot-nhap-nhanh] [role=group]' 'role=region[name="Quan trọng"]'
playwright-cli -s=a eval "document.querySelector('[data-id=o-han-ngay]').value"
```

Handles, in order of preference:
1. `data-id` attributes. They are stable and come from the design mockup
   (`[data-id=menu-cai-dat]`, `[data-id=nut-chay]`).
2. Role and accessible name (`role=button[name="Bỏ qua"]`).
3. Refs from the latest snapshot. They change after every snapshot.

Navigation: `[data-id=menu-actually-output]`, `menu-pomodoro`,
`menu-thoi-khoa-bieu`, `menu-lo-trinh`, `menu-muc-tieu`, `menu-nhat-ky`, `menu-ghi-chu`, `menu-cai-dat`.
Per-feature recipes are in [features/README.md](features/README.md).

Motion follows the Windows setting for animations, which is off on the owner's laptop, so nothing moves there by
default. To see it, call `page.emulateMedia({ reducedMotion: 'no-preference' })` first in `run-code`, act, then read
`document.getAnimations()`. Without that call the list must stay empty, except for rows sliding during a desktop drag. Do not change the Windows setting.

Read stored state (read-only; only SELECT, WITH or PRAGMA is accepted):

```powershell
./scripts/verify.ps1 db "select title, quadrant, due_at from task where deleted_at is null"
```

Times are stored as Unix milliseconds in UTC. The machine is UTC+7, so 21:00 local is 14:00 UTC.
The `setting` table is `id` + `value`, and `value` holds JSON (`"\"continuous\""`); read it with `json_extract(value,'$')`.

Act as an AI app through the real MCP bridge (`self-manager-mcp.exe`, built on demand):

```powershell
./scripts/verify.ps1 mcp calls.jsonl                  # or: mcp calls.jsonl -Client Cursor -Name b
```

`calls.jsonl` holds one call per line, `{"tool": "add_task", "arguments": {"title": "…"}}`. The
output starts with two lines (app version, tool count), then one JSON line per call with `ok` and `result` or `error`. See [features/ai-apps.md](features/ai-apps.md).

## Evidence

Put proof in `target/verify-evidence/<feature>/`. `target/` is ignored by git, and cleanup never touches it.
For each proof:

```bash
E=target/verify-evidence/<feature>; mkdir -p $E
playwright-cli -s=a snapshot '<region>' --filename=$E/<step>.aria.md
playwright-cli -s=a screenshot --filename=$E/<step>.png
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/verify.ps1 db "<select>" > $E/<step>.json
```

Proof standards:
- Use the real user path: clicks, typing and drag in the UI. Do not call
  `window.__TAURI__` / `invoke` directly, and do not seed rows through SQL.
- Capture the action and the result: the tree before and after, not only the final screen.
- Check side effects in the database as well as on screen (row written, quadrant
  changed, diary text stored encrypted).
- Mocks are not used. The whole Rust core runs for real.

## Cleanup

```powershell
./scripts/verify.ps1 stop          # instance "a"; stop -Name b; stop -All
```

`stop` does the following:
- detaches the playwright session;
- stops the app pid it recorded, after checking that it is this repo's debug exe;
- stops Vite only if `start` launched it and no other instance is still running.

It knows only the pid that `start` recorded. An app that restarted itself (a restore) or that you started
by hand keeps running, and `stop` still removes the state file and may stop Vite. Note that pid and stop it
first, after checking that its path is this repo's debug exe.

It never stops by process name. The user may have the **installed** app running
(`D:\App\Self Manager\self_manager_app.exe`), and it must stay up.
Evidence in `target/verify-evidence/` survives.
Data folders stay in `%TEMP%\self-manager-verify\`. The repo's safety rules forbid recursive deletes, so those folders are left for the OS temp cleanup.

## Android

The phone app is the same Rust core in a Tauri Android build, with a phone layout
(`ui/src/mobile/`, bottom tabs `[data-id=thanh-tab]`: Actually Output, Pomodoro, Lịch, Ghi chú, Thêm).
To drive the phone layout on the desktop debug build, run
`playwright-cli -s=a localstorage-set sm-mobile 1`, then `playwright-cli -s=a reload`
([features/phone-shell.md](features/phone-shell.md)). It only works while the page comes from
the Vite dev server. Android-only parts (native scanner, scheduled notifications, Keystore)
still need a device.

All device steps go through `scripts/android.ps1`; from bash send its output to a file as with
`verify.ps1`.

```bash
A(){ powershell -NoProfile -ExecutionPolicy Bypass -File scripts/android.ps1 "$@" > target/android.log 2>&1; local r=$?; cat target/android.log; return $r; }
A build                  # emulator APK (x86_64); prints BUILT … size=…MB
A build -Target aarch64  # real phone APK, copied to target/android/SelfManager-arm64-debug.apk
A build -Version 9.9.9   # emulator APK that reports this version, to test the self-update
A install                # adb install -r of the APK built last, on the one adb device
A attach                 # opens the app, forwards its WebView, playwright-cli session "phone"
A detach
```

- Device: the emulator `Medium_Phone_API_37.0`
  (`%LOCALAPPDATA%\Android\Sdk\emulator\emulator.exe -avd Medium_Phone_API_37.0 -no-snapshot-save -no-audio`),
  or a real phone over wireless debugging: `adb pair <ip>:<port>` with the code shown on the
  phone, then `adb connect <ip>:<port>`. `adb devices` must list exactly one device.
- Drive the WebView with `playwright-cli -s=phone …` like the desktop. Native screens
  (permission prompts, the QR scanner) are outside the WebView: read them with
  `adb exec-out uiautomator dump /dev/tty` and tap the centre of a node's `bounds` with
  `adb shell input tap <x> <y>`. `adb exec-out screencap -p > shot.png` takes a picture.
- Read app data with `adb shell run-as app.selfmanager.android …` (debug builds only):
  the database is `./selfmanager.db`, secrets are `shared_prefs/keyring-default.xml`
  (values encrypted with an Android Keystore key; never print them).
- With the on-screen keyboard open, playwright's hit test can report a visible button as
  covered. Tap it with `adb shell input tap`, or close the keyboard first.
  `adb shell input keyevent KEYCODE_BACK` can close the app itself; prefer a tap.
- Timer alarms: `adb shell dumpsys alarm | grep -A3 TimedNotificationPublisher` lists the
  scheduled phase ends (`window=0 exactAllowReason=policy_permission` means exact), and
  `adb shell dumpsys notification --noredact` shows what was posted.
- The debug APK is debuggable (its WebView is open to devtools). Never hand it out as a release.
