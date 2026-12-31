# Backup

The user saves an encrypted copy of the data as one file and restores it later, also on another
device. The app picks the place: the Downloads folder.

## Sub-features

- `bak-save` asks for a password twice and saves `SelfManager-<date>-<time>.smbackup` to Downloads.
- `bak-refuse` refuses a password under 8 or over 200 characters, or two that differ.
- `bak-restore` picks a file, shows what it holds, then merges it into the current data.

## How to get to it (user POV)

- Choose `Cài đặt` (`[data-id=menu-cai-dat]`), section `Sao lưu` (`[data-id=cd-sao-luu]`): `[data-id=cd-xuat-sao-luu]` or `[data-id=cd-khoi-phuc-sao-luu]`.
- Phone layout: Thêm → Cài đặt (`[data-id=tab-them]`, `[data-id=di-cai-dat]`).

## Driving it with playwright-cli

Preconditions: fresh instance `a`, doctor all `ok`, welcome dialog closed, at least one task.

- **Refuse.** Click `[data-id=cd-xuat-sao-luu]`, fill `#bk-p1` and `#bk-p2` with `ngan`, click `[data-id=o-xuat-sao-luu] button.nut`.
  Result: `Mật khẩu sao lưu cần ít nhất 8 ký tự`, and nothing is saved. With 201 characters in both: `Mật khẩu tối đa 200 ký tự`.
- **Mismatch.** Fill `#bk-p1` with `matkhau123` and `#bk-p2` with `matkhau124`, then click `Lưu`. Result: `Hai lần nhập mật khẩu không khớp`.
- **Save.** Fill both with `matkhau123` and click `Lưu` again.
  Result: the dialog closes, the toast reads `Đã lưu vào thư mục Downloads: <file>`, and that file is in `<data folder>/Downloads` (a debug instance never writes to the real Downloads).
- **Restore.** Only on Android, see below: on Windows the file is picked in a native dialog.
- **Proof.** The toast text and the file listing in `target/verify-evidence/backup/`.

## On Android

- Save as above; `adb shell ls /sdcard/Download` lists the file. Delete it afterwards.
- `detach` is not needed: click `cd-khoi-phuc-sao-luu` with `eval "document.querySelector('[data-id=cd-khoi-phuc-sao-luu]').click()"`, then tap the file in Android's picker with `adb shell input tap` (centres from `uiautomator dump`).
  Result: `[data-id=o-khoi-phuc-sao-luu]` opens. Fill the password, choose `Kiểm tra file`, read `Nội dung: …`, fill `#bk-rec` with the diary's recovery code when it is asked for (a file whose diary has none does not show it), choose `Khôi phục & gộp dữ liệu`: toast `Đã khôi phục dữ liệu từ bản dự phòng`.

## Gotchas

- Saving takes about a second (the password is stretched on purpose); wait for the dialog to close.
- A diary without a recovery code adds a warning to the toast.
- An AI app can ask for a save or a restore; see [ai-apps.md](./ai-apps.md).
- The automatic copies are another feature: [Data copies](./data-copies.md).
