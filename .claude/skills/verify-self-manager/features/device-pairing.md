# Device pairing

Two devices on the same local network pair by scanning a one-time QR code, then
sync their data over pinned TLS. Changes on one appear on the other while both
are running.

## Sub-features

- `pair-show-qr` shows a single-use QR code that lasts 5 minutes.
- `pair-scan-picture` pairs by choosing a picture of the other device's QR code.
- `pair-live-sync` makes a task added on one instance appear on the other.
- `pair-revoke` removes a paired device.

## How to get to it (user POV)

- Choose `Cài đặt` (`[data-id=menu-cai-dat]`), then the `Đồng bộ thiết bị` section (`[data-id=cd-dong-bo]`).
- Choose `Hiện mã QR` (`[data-id=cd-hien-qr]`) on one device, and `📷 Quét mã QR` (`[data-id=cd-quet-qr]`) on the other.

## Driving it with playwright-cli

Preconditions:

- Two instances: `verify.ps1 start` (a, port 9222) and `verify.ps1 start -Name b -Port 9333`, both doctor `ok`, both welcome dialogs closed.
- Windows Firewall allows the debug exe on private networks. The first start may show a Windows prompt that must be accepted by a person.

- **Show QR on a.** Open Settings on `a` and run `playwright-cli -s=a click '[data-id=cd-hien-qr]'`.
  Result: `[data-id=cd-ma-qr]` shows the code.
- **Picture of the QR.** Run `playwright-cli -s=a screenshot '[data-id=cd-ma-qr]' --filename=target/verify-evidence/device-pairing/qr.png`.
- **Scan on b.** Open Settings on `b` and run `playwright-cli -s=b click '[data-id=cd-quet-qr]'`.
  Choose `Chọn ảnh mã QR` and answer the file chooser with `playwright-cli -s=b upload target/verify-evidence/device-pairing/qr.png`.
  Result: each instance lists the other under paired devices (`[data-id^=tb-]`), and the header chip leaves `Chưa ghép máy`.
  `verify.ps1 db "select name, type from paired_device"` (and `-Name b`) returns one row each.
- **Live sync.** Add a task on `a` (see [actually-output.md](./actually-output.md)).
  Result: `find` on session `b` shows it within a few seconds, and `verify.ps1 db -Name b "select title from task"` returns it.
- **Proof.** Snapshot `[data-id=cd-dong-bo]` on both, plus the `paired_device` rows and the synced task row.

## Gotchas

- Not yet run with this skill. Pairing was proven on 2026-12-17 with an older CDP script; fix this file on the first run.
- If both instances have a diary, pairing asks for both PINs (`[data-id=o-gop-nhat-ky]`). Pair before setting up a diary unless that merge is what you are testing.
- The webcam path needs a camera. In WebView2, `--use-fake-device-for-media-stream` gives a test pattern that holds no QR. Use the picture path.
- The QR expires after 5 minutes and works once. Show a new one for each attempt.
- Stop both instances with `verify.ps1 stop -All`.
