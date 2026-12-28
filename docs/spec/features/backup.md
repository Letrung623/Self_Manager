---
summary: Sao lưu ra một file .smbackup mã hoá bằng mật khẩu (Argon2id + XChaCha20-Poly1305) và khôi phục bằng cách gộp vào dữ liệu hiện có, kể cả nhật ký của máy khác qua mã khôi phục.
code: [crates/core/src/backup/mod.rs, crates/core/src/crypto.rs, crates/core/src/sync/merge.rs, crates/core/src/diary/keys.rs, crates/app/src/backup_files.rs, crates/app/src/commands.rs, ui/src/pages/SettingsPage.svelte]
tables: [setting, category, goal, roadmap_item, timetable, event, task, small_task, daily_completion, focus_session, penalty_event, diary_key, diary_entry, note_image, note]
related: [settings.md, diary.md, sync-pairing.md, ai-reading.md, ../data-model.md]
---
# Sao lưu & khôi phục

## Mục đích

Cho người dùng một bản dự phòng nằm ngoài app (USB, ổ khác) để mang sang máy mới hoặc cứu dữ liệu, mà không cần
tài khoản hay máy chủ. File mã hoá hoàn toàn bằng mật khẩu người dùng đặt. Khôi phục là **gộp**, không bao giờ xoá
dữ liệu mới hơn trên máy.

## Hành vi

Mục "Sao lưu" (`cd-sao-luu`) trong [Cài đặt](settings.md):
"Xuất file dự phòng mã hóa bằng mật khẩu, hoặc khôi phục lại trên máy này".

**Lưu bản dự phòng** ("Lưu bản dự phòng ra file", `cd-xuat-sao-luu`):
1. Hộp `o-xuat-sao-luu` "Lưu bản dự phòng": "Đặt mật khẩu (tối thiểu 8 ký tự) để mã hóa file dự phòng. Hãy nhớ mật khẩu này vì
   không có cách khôi phục nếu quên. File được lưu vào thư mục Downloads." Ô "Mật khẩu sao lưu", "Nhập lại mật khẩu".
2. "Lưu": UI kiểm < 8 ký tự → "Mật khẩu sao lưu cần ít nhất 8 ký tự"; khác nhau → "Hai lần nhập mật khẩu không khớp".
3. App tự lưu vào thư mục Downloads, **không hỏi chỗ lưu** (BR-BAK-11).
4. `backup.export {password}`. Xong: toast "Đã lưu vào thư mục Downloads: <tên file>"; nếu nhật ký có mà chưa có mã khôi phục
   (`warning = "no_recovery_code"`) thì thêm "(lưu ý: chưa có mã khôi phục nên nhật ký không mở được trên máy khác)".
   Lỗi hiện trong hộp, hộp không đóng.

**Khôi phục từ file** ("Khôi phục từ file", `cd-khoi-phuc-sao-luu`):
1. Hộp thoại mở file (lọc `.smbackup`) → hộp `o-khoi-phuc-sao-luu` "Khôi phục từ bản dự phòng".
2. "Nhập mật khẩu đã dùng khi tạo bản dự phòng:" → "Kiểm tra file" (hoặc Enter) → `backup.inspect`.
3. Hiện tóm tắt: "Từ máy: …", "Ngày tạo: …", "Nội dung: x việc · y thời khóa biểu · z mục tiêu · n trang nhật ký".
   Nếu cần: ô "Mã khôi phục nhật ký của bản dự phòng" (placeholder `XXXX-XXXX-XXXX-XXXX`, UI chuẩn hoá định dạng trước khi gửi).
4. "Khôi phục & gộp dữ liệu" → `backup.restore {source, password, recovery_code?}` → toast "Đã khôi phục dữ liệu từ bản dự phòng",
   trang tải lại. Lỗi hiện trong hộp. Trên máy mới, nhật ký sau đó ở trạng thái "cần mã khôi phục" — xem [diary.md](diary.md).

**App AI nhờ (MCP, chỉ Windows).** Tool `ask_user_to_save_backup` / `ask_user_to_restore_backup` đưa cửa sổ lên,
mở Cài đặt và hỏi "🤖 <app AI> nhờ bạn …". Đồng ý thì chạy đúng luồng trên; mật khẩu, tên file và kết quả không bao giờ
tới app AI. Xem [mcp.md](mcp.md) BR-MCP-06.

## Quy tắc

- **BR-BAK-01 (gốc BR-22) Định dạng file** ([`backup/mod.rs`](../../../crates/core/src/backup/mod.rs)).

  | Byte | Nội dung |
  |---|---|
  | 0–3 | magic `SMBK` |
  | 4–5 | phiên bản định dạng, u16 LE (hiện tại `1`) |
  | 6–17 | Argon2id `m` (KiB), `t`, `p`, mỗi số u32 LE |
  | 18–33 | salt 16 byte |
  | 34–57 | nonce 24 byte |
  | 58– | một khối XChaCha20-Poly1305 (ciphertext + tag) của JSON `{created_at, device_name, rows}` |

  58 byte đầu là dữ liệu liên kết (AAD) của khối mã, nên sửa header cũng làm hỏng giải mã. `rows` là danh sách
  `{table, row}` giống gói đồng bộ ([`export_rows`](../../../crates/core/src/sync/merge.rs)).
- **BR-BAK-02 Mật khẩu và KDF** ([`crypto.rs`](../../../crates/core/src/crypto.rs)). Mật khẩu 8–200 ký tự (core); khoá 32 byte =
  Argon2id v1.3 (mật khẩu, salt ngẫu nhiên), m = 64 MiB, t = 3, p = 1, không có bí mật thiết bị — file mở được trên bất kỳ máy nào
  biết mật khẩu. Khi đọc, tham số trong header chỉ được chấp nhận nếu m ∈ [8 MiB, 256 MiB], t ∈ [1, 10], p = 1.
- **BR-BAK-03 (gốc BR-22) Có gì trong file.** Mọi dòng (kể cả tombstone) của các bảng đồng bộ: `setting`, `category`, `goal`,
  `roadmap_item`, `timetable`, `event`, `task`, `small_task`, `daily_completion`, `focus_session`, `penalty_event`, `diary_key`,
  `diary_entry` (nhật ký vẫn là ciphertext), `note`, `note_image`. **Không có**: `ai_key` (lọc cả khi xuất lẫn khi khôi phục), `diary_key.pin_wrap`
  (đặt null), máy đã ghép và bí mật ghép, `timer_state`, `app_meta` (id/tên máy, lựa chọn cục bộ), bộ đếm sai PIN, mọi bí mật trong OS keystore.
  `recovery_wrap` của nhật ký **có** trong file.
- **BR-BAK-04 Ghi an toàn.** Ghi ra `<đích>.part` rồi đổi tên thành đích; lỗi thì xoá `.part`, file cũ ở đích không bị hỏng.
- **BR-BAK-05 Cảnh báo mã khôi phục.** Xuất trả `warning = "no_recovery_code"` khi máy có khoá nhật ký chính mà chưa có `recovery_wrap`
  (PIN không đi theo file, nên trên máy khác các trang không mở được). Không có nhật ký thì `"none"`.
- **BR-BAK-06 Kiểm tra trước.** `backup.inspect` giải mã và trả tóm tắt mà không ghi gì. Đếm dòng **còn sống** của `task`, `timetable`, `goal`;
  trang nhật ký = số ngày khác nhau có ciphertext (0 nếu nhật ký trong file không mở được). File > 512 MiB hoặc không phải file → không đọc.
- **BR-BAK-07 Kế hoạch nhật ký.** So khoá nhật ký chính (`status = active`, cũ nhất) của máy và của file:
  - không có khoá ở một bên, hoặc cùng id → **gộp thẳng** (`Merge`);
  - khác id và khoá trong file có `recovery_wrap` → **chuyển** (`Convert`): `needs_recovery_code = true`, bắt buộc nhập mã khôi phục của file;
  - khác id và file không có mã khôi phục → **không đọc được** (`Unreadable`): bỏ mọi dòng `diary_*` của file, phần còn lại vẫn khôi phục.
- **BR-BAK-08 Chuyển nhật ký máy khác.** Mã khôi phục bị giới hạn số lần thử chung với nhật ký (`Attempt::Recovery`). Đúng mã: khoá nhật ký
  của file được cất vào OS keystore (`diary_pending:{key_id}`), khoá đó trong file đổi thành `retired`, các trang của nó đổi id/`device_id`
  (gắn hậu tố `~{8 ký tự cuối key_id}`) để không đè trang sẵn có; lần mở nhật ký kế tiếp chuyển các trang đó sang khoá của máy này
  (trang cùng ngày được nối lại). Chi tiết ở [diary.md](diary.md).
- **BR-BAK-09 (gốc BR-22) Khôi phục là gộp.** Các dòng được gộp bằng đúng luật đồng bộ (dấu phiên bản theo từng cột, mới hơn thắng —
  [sync-pairing.md](sync-pairing.md)); không xoá dữ liệu mới hơn trên máy. Khôi phục cùng file hai lần cho cùng kết quả.
  Sau khi gộp: chạy lại bộ lập lịch (quá hạn, sang ngày), huỷ phạt không còn đúng, khoá nhật ký nếu khoá đang mở bị thay, phát `data_changed`.
- **BR-BAK-10 (gốc UC-19 E1) Lỗi thì không đổi gì.** Mọi lỗi đọc/giải mã/mã khôi phục xảy ra trước khi gộp; phần gộp chạy trong một
  giao dịch. Ngoại lệ duy nhất: lần thử mã khôi phục (đúng hay sai) được ghi vào bộ đếm thử của nhật ký.
- **BR-BAK-11 App tự chọn chỗ lưu** ([`backup_files.rs`](../../../crates/app/src/backup_files.rs); chủ dự án quyết định 25/12/2026).
  File `SelfManager-YYYY-MM-DD-HHMMSS.smbackup` (giờ máy, nên lần lưu sau không đè lần trước) trong thư mục Downloads của người dùng:
  dễ tìm, và còn lại khi gỡ app. Android ghi qua `MediaStore` (`saveToDownloads` trong `PhonePlugin.kt`), không cần quyền; Android 9 trở
  xuống xin quyền bộ nhớ. Khôi phục vẫn mở hộp chọn file, vì file có thể đến từ máy khác.

## Trạng thái & lỗi

| Command | Mã / reason | Thông điệp |
|---|---|---|
| export | `VALIDATION` / `backup_password_length` | "Mật khẩu cần ít nhất 8 ký tự" (cả khi > 200 ký tự) |
| export | `IO` / `backup_write_failed` | "Không ghi được file dự phòng ở chỗ này" (core) / "Không lưu được file dự phòng vào thư mục Downloads" (app) |
| export | `VALIDATION` / `backup_too_large` | "Dữ liệu nhiều ảnh quá nên không tạo được bản dự phòng, hãy xóa bớt ghi chú có ảnh" (file > 512 MiB) |
| inspect, restore | `IO` / `backup_read_failed` | "Không đọc được file này" |
| inspect, restore | `VALIDATION` / `not_a_backup` | "File này không phải bản dự phòng hoặc đã bị hỏng" (sai magic, quá ngắn, KDF lạ, JSON hỏng) |
| inspect, restore | `VERSION` / `backup_too_new` | "Bản dự phòng này từ phiên bản mới hơn, hãy cập nhật app" |
| inspect, restore | `AUTH_FAILED` / `wrong_backup_password` | "Sai mật khẩu, hoặc file đã bị hỏng" (cả file bị cắt cụt/sửa byte) |
| restore | `VALIDATION` / `recovery_code_required` | "Hãy nhập mã khôi phục nhật ký của bản dự phòng" |
| restore | `AUTH_FAILED` / `wrong_recovery_code` | "Mã khôi phục không đúng" |
| restore | `RATE_LIMITED` / `rate_limited` | "Thử sai quá nhiều lần, vui lòng đợi n giây" |

## Dữ liệu

Xuất chỉ đọc DB. Khôi phục ghi vào các bảng ở front-matter qua bộ gộp đồng bộ, có thể ghi OS keystore (BR-BAK-08).
`BackupSummary {created_at, device_name, tasks, timetables, goals, notes, diary_pages, needs_recovery_code}` là kết quả của cả inspect và restore.

## Commands

- `backup.export {password}` → `{warning: "none" | "no_recovery_code", file_name}`.
- `backup.inspect {source, password}` → `BackupSummary`.
- `backup.restore {source, password, recovery_code?}` → `BackupSummary`.

Định nghĩa trong [`commands.rs`](../../../crates/app/src/commands.rs); `source` lấy từ hộp thoại hệ thống (`pickFile`), là
đường dẫn hoặc URI `content://` (Android; app chép tạm vào cache rồi xoá).

## Giao diện

`cd-sao-luu`, `cd-xuat-sao-luu`, `cd-khoi-phuc-sao-luu`, hộp `o-xuat-sao-luu` (`bk-p1`, `bk-p2` là `id`), `o-khoi-phuc-sao-luu`
(`bk-rec`). Các nút trong hộp không có `data-id`; tìm theo chữ ("Lưu", "Kiểm tra file", "Khôi phục & gộp dữ liệu", "Hủy").
Escape đóng cả hai hộp. Điện thoại dùng chung trang Cài đặt (Thêm → Cài đặt).

## Kiểm thử

- [`diary_backup.rs`](../../../crates/core/tests/diary_backup.rs): `ac_57_restore_on_fresh_install` (tóm tắt, khôi phục hai lần, nhật ký cần mã khôi phục),
  `restore_moves_pages_of_another_diary` (thiếu mã → `VALIDATION`, sai mã → `AUTH_FAILED`, đúng mã → trang hai máy nối lại),
  `ac_58_bad_backup_changes_nothing` (mật khẩu ngắn, thư mục không tồn tại, sai mật khẩu, byte bị lật, file cụt, không phải bản dự phòng,
  phiên bản mới hơn, file đã xoá), `p_13_backup_excludes_secrets` (không `pin_wrap`, không máy đã ghép).
- [`ai.rs`](../../../crates/core/tests/ai.rs) `forget_and_backup_leave_no_key_behind`; [`contracts.rs`](../../../crates/app/tests/contracts.rs) `contract_diary_and_backup`.
- [`aiDialog.test.ts`](../../../ui/src/tests/aiDialog.test.ts) "saves a backup without asking where, and names the file".
- App thật: lưu thì lái được (bản debug ghi vào `<thư mục test>/Downloads`); mở file là hộp thoại hệ thống nên verify không lái được (xem "Gotchas" trong
  [verify timetable-import](../../../.claude/skills/verify-self-manager/features/timetable-import.md)); chứng minh bằng test Rust.

## Ghi chú

- Android: đã thử lưu và khôi phục qua hộp chọn file trên máy ảo API 37 (25/12/2026). Nhánh xin quyền cho Android 9 trở xuống chưa thử.
- Thông điệp core khi mật khẩu > 200 ký tự vẫn là "cần ít nhất 8 ký tự".
- Lệch spec gốc:
  - UC-19 mở hộp thoại lưu của hệ thống; code tự lưu vào Downloads (BR-BAK-11).
  - BR-22 không nhắc khoá AI; code loại `ai_key` khỏi file.
  - BR-22: "thiết bị không có `pair_secret` và PIN … mở bằng mã khôi phục" — code đúng như vậy (trạng thái `needs_recovery`), và còn thêm đường
    `Unreadable` (file không có mã khôi phục, máy đã có nhật ký khác) bỏ phần nhật ký thay vì từ chối cả file.
