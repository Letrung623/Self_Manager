# Device pairing

Two devices on the same local network pair by scanning a one-time QR code, then
sync their data over pinned TLS. Changes on one appear on the other while both
are running.

## Sub-features

- `pair-show-qr` shows a single-use QR code that lasts 5 minutes.
- `pair-scan-picture` pairs by choosing a picture of the other device's QR code.
- `pair-live-sync` makes a task added on one instance appear on the other.
- `pair-sync-now` reconnects on request (`Đồng bộ ngay`) and shows the sync log (`Nhật ký đồng bộ`).
- `pair-revoke` removes a paired device (`Gỡ`) on the device where it is pressed.
- `pair-rename` renames this device (`Tên máy này`, `[data-id=cd-ten-may]`).

## How to get to it (user POV)

- Choose `Cài đặt` (`[data-id=menu-cai-dat]`), then the `Đồng bộ thiết bị` section (`[data-id=cd-dong-bo]`).
- Choose `Hiện mã QR` (`[data-id=cd-hien-qr]`) on one device, and `📷 Quét mã QR` (`[data-id=cd-quet-qr]`) on the other.
- The header chip `[data-id=trang-thai-dong-bo]` shows the sync state (`Chưa ghép máy`, `Đang đồng bộ`, `Đã đồng bộ`, `Mất kết nối`).

## Driving it with playwright-cli

Preconditions:

- Two instances: `verify.ps1 start` (a, port 9222) and `verify.ps1 start -Name b -Port 9333`, both doctor `ok`, both welcome dialogs closed.
- Windows Firewall allows the debug exe on private networks. The first `Hiện mã QR` or scan (or a start with a paired device) may show a Windows prompt that must be accepted by a person.

- **Rename b.** Open Settings on `b`, run `playwright-cli -s=b fill '[data-id=cd-ten-may]' 'May B'`, then `press Enter`.
  Result: toast `Đã đổi tên máy`; `verify.ps1 db -Name b "select value from app_meta where key='device_name'"` returns `May B`. This tells the two instances apart, which otherwise share the machine name.
- **Show QR on a.** Open Settings on `a` and run `playwright-cli -s=a click '[data-id=cd-hien-qr]'`.
  Result: `[data-id=cd-ma-qr]` shows the code, and the large QR dialog `[data-id=o-ma-qr-lon]` opens over the page.
- **Picture of the QR.** Run `playwright-cli -s=a screenshot '[data-id=o-ma-qr-lon] .qr-lon' --filename=target/verify-evidence/device-pairing/qr.png`.
- **Scan on b.** Open Settings on `b` and run `playwright-cli -s=b click '[data-id=cd-quet-qr]'`, then `playwright-cli -s=b click 'text=Chọn ảnh mã QR'`.
  The output reports `[File chooser]: can be handled by upload`. Answer it with `playwright-cli -s=b upload <absolute path to qr.png>`.
  Result: after up to about 10 seconds both chips' `aria-label` read `Đã đồng bộ` (`Đang đồng bộ` until then), the large QR dialog on `a` closes by itself, and each instance lists the other under `[data-id=cd-dong-bo]` in a row `[data-id=tb-<device id>]` with a `Gỡ` button.
  `verify.ps1 db "select name, type from paired_device where revoked_at is null"` (and `-Name b`) returns one row each, `type: "computer"`.
- **Live sync.** Open `[data-id=menu-actually-output]` on both; a page that is not open is not in the tree. Add a task on `a` (see [actually-output.md](./actually-output.md)).
  Result: `find` on session `b` shows it within a few seconds, and `verify.ps1 db -Name b "select title from task"` returns it.
- **Sync now and log.** In Settings on `b`, run `playwright-cli -s=b click '[data-id=cd-dong-bo-ngay]'`.
  Result: toast `Đã đồng bộ`. Click `[data-id=cd-nhat-ky-dong-bo] summary`: the list has `Đã kết nối và đồng bộ` and `Đã nhận dữ liệu mới`. `[data-id=cd-chep-nhat-ky]` copies the log to the clipboard.
- **Revoke.** On `b`, open Settings again and run `playwright-cli -s=b click '[data-id=cd-dong-bo] [data-id^=tb-] >> role=button[name="Gỡ"]'`, then confirm with `playwright-cli -s=b click 'role=dialog[name="Gỡ ghép đôi"] >> role=button[name="Gỡ"]'`.
  Result: `verify.ps1 db -Name b "select name, revoked_at is not null as revoked from paired_device"` returns `revoked: 1`, and `b`'s chip reads `Chưa ghép máy`. The row stays; it is not deleted.
  Revoking is one-sided: nothing is sent to `a`. On `a` the row keeps `revoked_at` null, and its chip and device row read `Mất kết nối`; within about 10 seconds `[data-id=cd-su-co-dong-bo]` says the other device removed the pairing.
- **Proof.** Snapshot `[data-id=cd-dong-bo]` on both, plus the `paired_device` rows and the synced task row.

## Gotchas

- Read the chip from `aria-label`. Its visible text is hidden on narrow layouts. In the phone shell the chip is plain lowercase text (`chưa ghép máy`) with no `aria-label`, and Settings is at Thêm → Cài đặt.
- `[data-id=cd-su-co-dong-bo]` names a sync problem (no network, other device unreachable, version or clock mismatch, network permission missing, pairing removed on the other device, data it cannot read) and is absent when all is well.
- The large QR dialog covers the page. An element screenshot of `[data-id=cd-ma-qr]` can catch the overlay; use `.qr-lon` inside `o-ma-qr-lon`, or press Escape first (the code stays).
- Upload the QR picture with the CLI's `click` and `upload` as above. Setting the file inside `run-code` pairs too, but leaves the file chooser open for the CLI and blocks every later `run-code`.
- If both instances have a diary of their own (not one already merged between them), pairing asks for both PINs (`[data-id=o-gop-nhat-ky]`). Pair before setting up a second diary unless that merge is what you are testing. One diary is fine (proven with a diary on `a` only).
- The webcam path needs a camera. With no camera the scan dialog shows a message and stays open, which is harmless; use the picture path.
- Each code lasts 5 minutes and is spent by the first attempt that reaches the other device, even a failed one, except when the two apps' sync versions differ. The dialog renews the code by itself 10 seconds before it expires, but a spent code stays on screen until then. For a new attempt press `Ẩn mã`, then `Hiện mã QR` again.
- Both debug instances report the same machine name (e.g. `ADMIN-PC`) until one is renamed.
- The QR dialog closes by itself only for a device that is new to the list. After a revoke on `b` alone, `a` still lists `b`, so on a second pairing close the dialog with Escape.
- Pairing the same two devices again deletes the old revoked row and writes a new one.
- Stop both instances with `verify.ps1 stop -All`.
