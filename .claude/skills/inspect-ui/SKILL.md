---
name: inspect-ui
description: Read and drive the running Self Manager app as a text accessibility tree instead of screenshots. Use to check a UI change in the real desktop app (Tauri/WebView2) or, once adb is installed, on the Android app.
---

# Inspect the UI as text

A snapshot is a YAML accessibility tree with a `ref` on every element. It is
cheaper than a screenshot, can be searched with `find`/`grep`, and the refs can
be clicked directly. Take a screenshot only when layout or colour is the question.

## Desktop (Windows, WebView2)

1. Start the debug app with a CDP (Chrome DevTools Protocol) port and a
   throwaway data folder. Real data and real keyring entries are never touched.

   ```powershell
   ./scripts/dev-inspect.ps1                      # port 9222, data in %TEMP%\self-manager-inspect
   ./scripts/dev-inspect.ps1 -Port 9333 -DataDir "$env:TEMP\sm-b"   # second instance, e.g. pairing
   ```

   It prints the app's pid. It also starts Vite on port 1420 if needed.

2. Attach and read:

   ```bash
   playwright-cli attach --cdp=http://127.0.0.1:9222 --session=sm
   playwright-cli -s=sm snapshot            # whole tree
   playwright-cli -s=sm find "Đồng bộ"      # only matching nodes with context
   playwright-cli -s=sm click e20           # use refs from the last snapshot
   playwright-cli -s=sm fill e85 "Trung"
   playwright-cli -s=sm eval "document.title"
   ```

   Refs change after every snapshot; take a new one after each action that
   changes the page.

3. Clean up only what you started: `playwright-cli -s=sm detach`, then stop the
   app pid the script printed, and the Vite `node.exe` listening on port 1420
   if the script started it.

Notes:
- A fresh data folder opens the welcome dialog first ("Bỏ qua" closes it).
  A click that fails with "intercepts pointer events" usually means a dialog is open.
- Tauri commands still run in the real Rust core, so this tests the whole app.
- For UI logic alone, `npm --prefix ui test` (Vitest with a fake core) is faster.

## Android (after Android Studio is installed)

`adb` ships with Android Studio (`%LOCALAPPDATA%\Android\Sdk\platform-tools`).
Connect with Wireless debugging (`adb pair <ip>:<port>`, then `adb connect <ip>:<port>`).

- Native view tree, any app:
  `adb exec-out uiautomator dump /dev/tty` prints the XML tree (text, resource-id, bounds).
  Tap by the centre of an element's bounds: `adb shell input tap <x> <y>`.
- The Tauri WebView on a debug build exposes the same CDP as desktop:
  `adb forward tcp:9223 localabstract:webview_devtools_remote_<pid>`
  (find the socket with `adb shell cat /proc/net/unix | grep devtools`), then
  `playwright-cli attach --cdp=http://127.0.0.1:9223 --session=phone`.
  Release builds turn WebView debugging off.
