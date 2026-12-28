# Data copies (Windows)

The app saves a copy of its data every hour and keeps the last three days. When it opens with
nothing in it although a copy exists, it offers that copy. A new user has no copy and is asked nothing.

## Sub-features

- `copy-new-user`: a fresh start shows only the welcome dialog.
- `copy-offer` asks `Tìm thấy dữ liệu cũ của bạn` before the welcome dialog.
- `copy-decline` (`Hủy`) shows the welcome; the next start asks again while the app is still empty.
- `copy-restore` (`Khôi phục`) opens the app again with the data.

## How to get to it (user POV)

- The offer appears by itself at a start, in `[data-id=o-xac-nhan]`.

## Driving it with playwright-cli

Preconditions: a fresh instance, welcome closed, three tasks added.

- **Copy.** Stop the app by its pid and start the same exe with the same `SELF_MANAGER_TEST_DIR` and `WEBVIEW2_*` variables that `verify.ps1 start` sets.
  Result: `<data folder>/.self-manager/data/selfmanager-<today>.db` exists.
- **Offer.** Stop the app, delete `<data folder>/selfmanager.db*`, start it the same way and attach again.
  Result: the dialog names the time of the copy and `3 việc`. `Hủy` shows the welcome. Start again: the dialog is back.
- **Restore.** Choose `Khôi phục`: the pid changes and `task` has three rows.
- **Proof.** The dialog text and the `task` counts in `target/verify-evidence/data-copies/`.

## Gotchas

- A fresh instance has no copy: an empty database is not copied, and the next look is an hour later or at the next start.
- A restore starts a new process, so `verify.ps1 stop` and `doctor` no longer know its pid. Attach again with `playwright-cli attach --cdp=http://127.0.0.1:9222 --session=a`, and stop the new pid yourself.
- An app started by hand is unknown to `verify.ps1 stop` as well: note each pid and stop it yourself before `stop`.
- `✕` and Escape decline the offer like `Hủy`.
- The click on `Khôi phục` may not return, because the page goes away.
