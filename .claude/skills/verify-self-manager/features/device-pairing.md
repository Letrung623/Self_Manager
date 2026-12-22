# Device pairing

Two devices on the same local network pair by scanning a one-time QR code, then
sync their data over pinned TLS. Changes on one appear on the other while both
are running.

## Sub-features

- `pair-show-qr` shows a single-use QR code that lasts 5 minutes.
- `pair-scan-picture` pairs by choosing a picture of the other device's QR code.
- `pair-live-sync` makes a task added on one instance appear on the other.
- `pair-revoke` removes a paired device (`Gỡ`).
- `pair-rename` renames this device (`Tên máy này`, `[data-id=cd-ten-may]`, `Đổi tên` or Enter). The new name shows on the paired device.

## How to get to it (user POV)

- Choose `Cài đặt` (`[data-id=menu-cai-dat]`), then the `Đồng bộ thiết bị` section (`[data-id=cd-dong-bo]`).
- Choose `Hiện mã QR` (`[data-id=cd-hien-qr]`) on one device, and `📷 Quét mã QR` (`[data-id=cd-quet-qr]`) on the other.
- The header chip `[data-id=trang-thai-dong-bo]` shows the sync state (`Chưa ghép máy`, `Đang đồng bộ`, `Đã đồng bộ`, `Mất kết nối`).

## Driving it with playwright-cli

Preconditions:

- Two instances: `verify.ps1 start` (a, port 9222) and `verify.ps1 start -Name b -Port 9333`, both doctor `ok`, both welcome dialogs closed.
- Windows Firewall allows the debug exe on private networks. The first start may show a Windows prompt that must be accepted by a person.

- **Rename b first.** On `b`, open Settings, fill `[data-id=cd-ten-may]` with `Máy B` and press Enter.
  Result: the toast `Đã đổi tên máy`, and `verify.ps1 db -Name b "select value from app_meta where key='device_name'"` returns `Máy B`. After pairing, `a` lists the device as `Máy B`.
- **Show QR on a.** Open Settings on `a` and run `playwright-cli -s=a click '[data-id=cd-hien-qr]'`.
  Result: `[data-id=cd-ma-qr]` shows the code, and the large QR dialog `[data-id=o-ma-qr-lon]` opens over the page.
- **Picture of the QR.** Run `playwright-cli -s=a screenshot '[data-id=o-ma-qr-lon] .qr-lon' --filename=target/verify-evidence/device-pairing/qr.png`.
- **Scan on b.** Open Settings on `b` and run `playwright-cli -s=b click '[data-id=cd-quet-qr]'`, then `playwright-cli -s=b click 'text=Chọn ảnh mã QR'`.
  The output reports `[File chooser]: can be handled by upload`. Answer it with `playwright-cli -s=b upload <absolute path to qr.png>`.
  Result: both chips' `aria-label` read `Đã đồng bộ`, and each instance lists the other under `[data-id=cd-dong-bo]` with a `Gỡ` button.
  `verify.ps1 db "select name, type from paired_device where revoked_at is null"` (and `-Name b`) returns one row each, `type: "computer"`.
- **Live sync.** Add a task on `a` (see [actually-output.md](./actually-output.md)).
  Result: `find` on session `b` shows it within a few seconds, and `verify.ps1 db -Name b "select title from task"` returns it.
- **Revoke.** On `b`, run `playwright-cli -s=b click '[data-id=cd-dong-bo] >> role=button[name="Gỡ"]'`, then confirm with `playwright-cli -s=b click 'role=dialog[name="Gỡ ghép đôi"] >> role=button[name="Gỡ"]'`.
  Result: `verify.ps1 db -Name b "select name, revoked_at is not null as revoked from paired_device"` returns `revoked: 1`. The row stays; it is not deleted.
- **Proof.** Snapshot `[data-id=cd-dong-bo]` on both, plus the `paired_device` rows and the synced task row.

## Gotchas

- Read the chip from `aria-label`. Its visible text is hidden on narrow layouts.
- The large QR dialog covers the page. An element screenshot of `[data-id=cd-ma-qr]` can catch the overlay; use `.qr-lon` inside `o-ma-qr-lon`, or press Escape first (the code stays).
- If both instances have a diary, pairing asks for both PINs (`[data-id=o-gop-nhat-ky]`). Pair before setting up a second diary unless that merge is what you are testing. One diary is fine.
- The webcam path needs a camera. With no camera the scan dialog shows a message and stays open, which is harmless; use the picture path.
- The QR expires after 5 minutes and works once. Show a new one for each attempt.
- Both debug instances start with the same machine name (e.g. `ADMIN-PC`). Rename one first (above) to tell them apart.
- Stop both instances with `verify.ps1 stop -All`.
