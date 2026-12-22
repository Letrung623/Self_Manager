---
summary: Nhật ký mỗi ngày một trang, khoá bằng PIN 6 số, mã hoá trên đĩa, mở lại bằng mã khôi phục, tự khoá sau 60 giây ở nền.
code: [crates/core/src/diary/mod.rs, crates/core/src/diary/keys.rs, crates/core/src/diary/pages.rs, crates/core/src/crypto.rs, crates/app/src/lib.rs, crates/app/src/platform.rs, ui/src/pages/DiaryPage.svelte, ui/src/pages/SettingsPage.svelte]
tables: [diary_key, diary_entry, pin_attempt, app_meta]
related: [sync-pairing.md, backup.md, settings.md, mobile-android.md, ../data-model.md, ../commands.md]
---
# Nhật ký

## Mục đích

Chỗ viết riêng tư mỗi ngày. Chữ chỉ tồn tại dạng rõ trong bộ nhớ khi nhật ký đang mở; trên đĩa,
trong bản sao lưu và trên đường truyền đồng bộ đều là ciphertext (bản mã). Các máy đã ghép dùng
chung một nhật ký và cùng một PIN.

## Hành vi

### Lần đầu: đặt PIN

1. Vào "Nhật ký" khi `diary.status` trả `state: none` → màn `[data-id=man-thiet-lap-pin]`, tiêu đề
   "Đặt mã PIN Nhật ký", mô tả "Tạo mã PIN 6 số để khóa nhật ký.".
2. Bấm 6 số trên bàn phím số (hoặc gõ phím số, Backspace để xoá). Đủ 6 số tự sang bước nhập lại:
   "Nhập lại 6 số vừa chọn để xác nhận.". Backspace khi bước 2 rỗng thì quay lại bước 1.
3. Bấm "Xác nhận tạo PIN" (chỉ bật khi đủ 6 số). Hai lần khác nhau → "Hai lần nhập PIN không khớp,
   hãy thử lại", về bước 1, xoá cả hai.
4. Gọi `diary.setup` → core tạo khoá, mở luôn nhật ký, trả `recovery_code`. UI hiện "Mã khôi phục
   của bạn" + "Chép mã này ra giấy hoặc nơi an toàn. Chỉ hiện một lần, phòng khi quên PIN.".
5. "Tôi đã chép lại" → tải lại trạng thái → `unlocked` → mở trang hôm nay.

### Mở khoá và viết

1. Trạng thái `locked` → `[data-id=man-khoa-pin]` "Nhật ký đang khóa" / "Nhập mã PIN 6 số để mở.",
   chấm `[data-id=cham-pin]`, phím `phim-0`…`phim-9`, `phim-xoa`.
2. Desktop: bấm `[data-id=nut-mo-khoa]` "Mở khóa" (hoặc Enter khi đủ 6 số). Điện thoại: tự gửi ở số
   thứ 6 nếu không đang phải chờ (prop `autoSubmit`, xem [mobile-android.md](mobile-android.md)).
3. `diary.unlock` trả `today` → mở trang ngày đó (`diary.get`) và danh sách xem lại (`diary.list`).
4. Ô `[data-id=o-viet-nhat-ky]` (placeholder "Hôm nay thế nào?"). Gõ → sau 1 giây không gõ thì
   `diary.save`. Chip trạng thái: "✎ Đang lưu...", "✎ Đang viết · đã lưu HH:MM", hoặc "✎ Đang viết".
5. Ngày đã mở được giữ nguyên dù qua 00:00. UI hỏi lại `app.state` mỗi 15 giây; khi ngày khác ngày
   đang mở thì hiện nút "Mở trang ngày mới (dd/mm/yyyy)".
6. Trong lúc đang mở, `data_changed` (ví dụ đồng bộ mang chữ máy khác về) chỉ nạp lại trang hôm nay
   khi không có chữ chưa lưu và không đang lưu.

### Xem lại trang cũ

1. Cột "Xem lại" (`[data-id=xem-lai-nay]`; trên màn hẹp mở bằng "📚 Xem lại") liệt kê các ngày đã
   viết, mới nhất trước, mỗi dòng "dd/mm/yyyy · Thứ" + dòng đầu (hoặc "(Trống)"), trừ ngày đang mở.
   Không có gì → "Chưa có trang nhật ký nào trước đây.". Còn nữa → "Xem thêm".
2. Chọn một ngày → lưu ngay chữ hôm nay nếu đang dở → màn chỉ xem `[data-id=trang-nhat-ky-cu]`
   ("👁 Chỉ xem"). "✎ Chỉnh sửa" → `[data-id=o-sua-ngay-cu]` ("✎ Đang sửa"), "Hủy" / "Lưu".
   Lưu → toast "Đã lưu trang nhật ký". Trang cũ không tự lưu.
3. Hủy, "← Về hôm nay" hoặc rời trang khi có sửa chưa lưu → hỏi "Bỏ thay đổi?" — "Nội dung vừa sửa
   chưa lưu sẽ bị hủy." (rời trang: "Trang nhật ký cũ đang sửa chưa được lưu.") nút "Bỏ thay đổi".

### Khoá

- "🔒 Khóa lại" (`[data-id=nut-khoa-lai]`), hoặc chuyển sang trang/tab khác: UI lưu chữ dở (trang
  hôm nay và trang cũ đang sửa) rồi gọi `diary.lock`, xoá chữ khỏi state, về màn khoá.
- Tự khoá ở nền: vòng lặp 1 giây trong [`run`](../../../crates/app/src/lib.rs) khoá khi cửa sổ mất
  focus (Windows) hoặc app bị `Suspended` (Android) liên tục ≥ 60 giây; lý do `background`. UI hẹn
  55 giây sau `blur`/`visibilitychange` ẩn để lưu chữ dở và khoá trước (`flushAndLock`).
- Core phát sự kiện `diary_locked` `{reason}` với `reason` ∈ `user`, `background`, `keys_changed`.

### Quên PIN, đổi PIN, mã khôi phục mới

- "Quên PIN? Dùng mã khôi phục" (`[data-id=nut-quen-pin]`) → hộp `[data-id=o-dung-ma-khoi-phuc]`
  "Mở bằng mã khôi phục": ô mã (placeholder `XXXX-XXXX-XXXX-XXXX`, UI chuẩn hoá thành 4 nhóm), "PIN mới
  (6 số)", "Nhập lại PIN mới", nút `kp-mo` "Mở khóa & đặt PIN mới" → `diary.recover` → mở trang hôm
  nay, toast "Đã mở khóa và đặt mã PIN mới".
- Trong hộp đó: "Mất cả PIN lẫn mã khôi phục? Xóa nhật ký và đặt PIN mới" → chế độ xoá: gõ đúng
  `XOA NHAT KY` + PIN mới hai lần → "Xóa nhật ký & đặt PIN mới" → `diary.erase` → tiêu đề "Đã tạo lại
  Nhật ký", hiện mã khôi phục mới, "Tôi đã chép lại".
- Cài đặt → "Bảo mật Nhật ký" (`[data-id=cd-bao-mat]`, hai nút tắt khi chưa có PIN, kèm "Vào mục
  Nhật ký để thiết lập mã PIN lần đầu."):
  - "Đổi mã PIN" (`cd-doi-pin`) → hộp `o-doi-pin`: "PIN hiện tại", "PIN mới (6 số)", "Nhập lại PIN
    mới", "Lưu PIN" → `diary.changePin` → toast "Đã đổi mã PIN".
  - "Tạo mã" (`cd-tao-ma-khoi-phuc`) → `o-nhap-pin-tao-ma` "Xác nhận mã PIN" ("Nhập mã PIN hiện tại để
    tạo mã khôi phục mới. Mã cũ sẽ hết hiệu lực.") → `diary.newRecoveryCode` → `o-ma-khoi-phuc` hiện mã
    (`ma-khoi-phuc-hien`, nút chép `kp-sao-chep`, "Tôi đã chép lại").

### Hai trạng thái đặc biệt

- `needs_recovery`: máy có nhật ký nhưng chưa mở được bằng PIN (khôi phục từ bản sao lưu, hoặc thiếu
  device secret). Màn khoá đổi thành "Cần mã khôi phục" + `[data-id=nut-nhap-ma-khoi-phuc]`; không
  có bàn phím PIN.
- `needs_unify`: hai máy đã ghép mà mỗi máy tự tạo nhật ký riêng trước khi đồng bộ. Màn "Gộp hai nhật
  ký": "PIN của máy này", "PIN của máy kia", nút `[data-id=nut-gop-nhat-ky]` "Gộp nhật ký" (khi phải
  chờ: "Đợi N giây") → `diary.unify` → toast "Đã gộp hai nhật ký thành một". Từ đó dùng PIN của nhật
  ký tạo trước. Gộp lúc ghép máy: xem [sync-pairing.md](sync-pairing.md).

## Quy tắc

- **BR-DIA-01 (gốc BR-17)** PIN đúng 6 chữ số ASCII `0-9`. Sai định dạng → `VALIDATION`
  `invalid_pin` "Mã PIN phải gồm 6 chữ số".
- **BR-DIA-02 (gốc BR-17)** Mỗi nhật ký có một diary key ngẫu nhiên 256 bit, chỉ lưu dạng bọc:
  - `pin_wrap` = XChaCha20-Poly1305 của key, KEK = Argon2id(PIN, `pin_salt` 16 byte, secret = device
    secret 32 byte), AAD `pin|<key_id>`.
  - `recovery_wrap` = như trên, KEK = Argon2id(mã khôi phục đã chuẩn hoá, `recovery_salt`, không
    secret), AAD `recovery|<key_id>`.
  - Tham số mặc định `m = 65536 KiB (64 MiB)`, `t = 3`, `p = 1`, đầu ra 32 byte, Argon2 v0x13, chạy
    trong `spawn_blocking`. Tham số đọc từ file/máy khác chỉ nhận `m` 8–256 MiB, `t` 1–10, `p = 1`,
    salt ≥ 8 byte; ngoài khoảng → `invalid_kdf_params`.
  - Blob bọc = nonce 24 byte ‖ ciphertext. Cột `kdf` (JSON) giữ `m,t,p`, hai salt (base64) và
    `secret_id` = hex 8 byte đầu SHA-256 của device secret.
- **BR-DIA-03 (gốc BR-17)** Device secret nằm trong kho khoá hệ điều hành, tên `diary_secret:<key_id>`,
  service `app.selfmanager.desktop` (Windows Credential Manager) hoặc `app.selfmanager.android` (kho
  app-private mã hoá bằng Android Keystore). Không bao giờ ghi vào DB hay bản sao lưu. Chép riêng file
  dữ liệu thì không thử PIN được.
- **BR-DIA-04 (gốc BR-17)** Mỗi trang = một hàng `diary_entry` cho mỗi cặp (ngày, máy), `id =
  "<date>:<device_id>"`. Bản rõ là JSON `{text, device_name}`, mã hoá XChaCha20-Poly1305 bằng diary
  key, nonce 24 byte ngẫu nhiên mỗi lần lưu, AAD `<date>|<máy viết>|<key_id>`.
- **BR-DIA-05 (gốc BR-17)** Mã khôi phục: 16 ký tự từ bảng `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`
  (không có I, O, 0, 1), dạng `XXXX-XXXX-XXXX-XXXX`. Khi kiểm, bỏ mọi ký tự không phải chữ/số và viết
  hoa. Tạo mã mới thay `recovery_wrap` nên mã cũ hết hiệu lực.
- **BR-DIA-06 (gốc BR-18)** Đếm sai riêng cho `pin` và `recovery` trong `pin_attempt`, còn qua khởi
  động lại. Dưới 5 lần sai: không chờ. Từ lần sai thứ 5: chờ `min(30 × 2^(n−5), 3600)` giây tính từ
  lần sai cuối (30, 60, 120 … tối đa 1 giờ). Đồng hồ bị lùi không làm ngắn thời gian chờ. Đúng thì về
  0. Đang phải chờ → `RATE_LIMITED` "Thử sai quá nhiều lần, vui lòng đợi N giây", `retry_after_s`.
  Không bao giờ xoá dữ liệu vì sai nhiều.
- **BR-DIA-07** Các thao tác cần PIN (`unlock`, `changePin`, `newRecoveryCode`, `unify`, gộp khi ghép
  máy) dùng chung bộ đếm `pin`. Kiểm hai PIN một lúc (`unify`, ghép máy) tính là **một** lần thử, thử
  cả hai thứ tự.
- **BR-DIA-08 (gốc UC-14 E2)** Trang được lưu vào ngày đã mở, kể cả khi qua 00:00. Không lưu cho ngày
  tương lai: `future_date` "Không viết trước cho ngày chưa tới được". Tối đa 200 000 ký tự:
  `text_too_long` "Trang này quá dài". Ngày phải dạng `YYYY-MM-DD`: `invalid_date` "Ngày không hợp lệ".
- **BR-DIA-09 (gốc UC-14)** Trang chưa có mà chữ rỗng/chỉ khoảng trắng thì không lưu gì. Chữ không đổi
  so với bản đang có thì không ghi lại.
- **BR-DIA-10 (gốc BR-20)** Cùng ngày được sửa trên hai máy trước khi đồng bộ: khi mở trang, các bản
  "còn sống" (chưa bị bản khác đã thấy nó che) được ghép theo thứ tự stamp, cách nhau dòng
  `--- Bản từ <tên máy> ---`. Bản nằm trọn trong bản khác bị bỏ. Kết quả ghép được lưu ngay thành bản
  của máy đang mở. Mỗi bản ghi `seen` (máy → stamp đã thấy) để biết bản nào đã được tính.
- **BR-DIA-11 (gốc UC-15)** Danh sách xem lại: 50 dòng mỗi trang, con trỏ là ngày cuối của trang
  trước; dòng = dòng không rỗng đầu tiên, cắt 120 ký tự; ngày có chữ rỗng không hiện.
- **BR-DIA-12 (gốc AC-42)** Tự khoá sau 60 giây liên tục ở nền; UI lưu chữ dở ở giây 55.
- **BR-DIA-13 (gốc UC-16 E4)** Xoá nhật ký cần gõ đúng `XOA NHAT KY` (`wrong_phrase` "Hãy gõ đúng
  “XOA NHAT KY” để xác nhận"); không cần PIN. Mọi khoá chưa xoá chuyển `erased` (bỏ hai wrap), xoá
  nonce/ciphertext của các trang thuộc chúng (hàng vẫn còn), tạo khoá + mã mới, reset cả hai bộ đếm,
  xoá secret cũ khỏi kho khoá, rồi `VACUUM` và `wal_checkpoint(TRUNCATE)` để không sót bản mã cũ.
- **BR-DIA-14** Khoá đang dùng ("primary") là khoá `active` cũ nhất (`created_at`, rồi `id`), để mọi máy
  chọn giống nhau. Khi gộp, khoá kia chuyển `retired`. Khi merge, `erased` > `retired` > `active` bất
  kể stamp. Nếu merge làm khoá đang mở không còn là primary → khoá nhật ký (`keys_changed`).
- **BR-DIA-15** Diary key và chữ chỉ nằm trong bộ nhớ (`Zeroizing`) khi đang mở; khoá là bỏ chúng.

## Trạng thái & lỗi

`diary.status` trả `{state, has_recovery_code, retry_after_s}`:

| `state` | Khi nào |
|---|---|
| `none` | Không có khoá `active` nào |
| `unlocked` | Đang mở trong phiên này |
| `needs_recovery` | Primary không có `pin_wrap`, hoặc máy không giữ device secret khớp `secret_id` |
| `needs_unify` | Có khoá khác (không `erased`, có `pin_wrap`) mà máy giữ secret và còn trang sống |
| `locked` | Còn lại |

| Mã | `reason` | Thông báo |
|---|---|---|
| `AUTH_FAILED` | `wrong_pin` | "Sai mã PIN" / "Một trong hai mã PIN không đúng" |
| `AUTH_FAILED` | `wrong_recovery_code` | "Mã khôi phục không đúng" |
| `RATE_LIMITED` | `rate_limited` | "Thử sai quá nhiều lần, vui lòng đợi N giây" |
| `LOCKED` | `diary_locked` | "Nhật ký đang khóa, hãy nhập mã PIN" (get/list/save khi khoá) |
| `CONFLICT` | `diary_exists` | "Nhật ký đã có mã PIN rồi" |
| `CONFLICT`→`AUTH_FAILED` | `diary_not_set_up` | "Nhật ký chưa có mã PIN" |
| `CONFLICT`→`AUTH_FAILED` | `diary_needs_recovery` | "Máy này chưa mở được nhật ký bằng PIN, hãy dùng mã khôi phục" |
| `CONFLICT` | `nothing_to_unify` | "Không có trang nhật ký nào cần gộp" |
| `IO` | `diary_page_damaged` | "Trang nhật ký này bị hỏng" |
| `IO` | `invalid_diary_kdf`, `crypto_failed`, `keyring_*` | "Dữ liệu khóa nhật ký bị hỏng", "Không mã hóa được dữ liệu", lỗi kho khoá |
| `VALIDATION` | `invalid_pin`, `invalid_date`, `future_date`, `text_too_long`, `wrong_phrase`, `invalid_cursor` | như ở Quy tắc; `invalid_cursor` "Vị trí trang không hợp lệ" |

`diary_not_set_up`/`diary_needs_recovery` là `CONFLICT` ở `unlock`, được đổi thành `AUTH_FAILED` ở
`changePin`/`newRecoveryCode`. Lỗi kiểm ở UI trước khi gọi: "Mã PIN mới phải gồm 6 chữ số và khớp
nhau", "Hai lần nhập PIN mới không khớp", "Nhập đủ mã PIN 6 số".

## Dữ liệu

| Bảng | Cột chính | Sync / backup |
|---|---|---|
| `diary_key` | `status` (`active`/`retired`/`erased`), `pin_wrap`, `recovery_wrap`, `kdf` | Sync. Backup bỏ `pin_wrap` |
| `diary_entry` | `date`, `device_id`, `key_id`, `nonce`, `ciphertext`, `seen` | Sync và backup (chỉ bản mã) |
| `pin_attempt` | `kind` (`pin`/`recovery`), `failures`, `last_failure_at` | Chỉ trên máy |

Đơn vị stamp khi merge: `diary_key` có `status` và nhóm `pin_wrap` (gồm `pin_wrap`, `recovery_wrap`,
`kdf`); `diary_entry` cả hàng là một đơn vị `entry`. Kho khoá OS còn có `diary_pending:<key_id>` (khoá
của nhật ký lạ khi khôi phục bản sao lưu, được chuyển mã vào khoá đang dùng ở lần mở kế tiếp rồi xoá —
xem [backup.md](backup.md)). Bảng đầy đủ: [../data-model.md](../data-model.md).

## Commands

| Command | Input | Output |
|---|---|---|
| `diary.status` | – | `DiaryStatus` |
| `diary.setup` | `{pin}` | `{recovery_code}` |
| `diary.unlock` | `{pin}` | `{today}` |
| `diary.lock` | – | `{}` |
| `diary.changePin` | `{current_pin, new_pin}` | `{}` |
| `diary.newRecoveryCode` | `{pin}` | `{recovery_code}` |
| `diary.recover` | `{code, new_pin}` | `{today}` |
| `diary.erase` | `{phrase, new_pin}` | `{recovery_code}` |
| `diary.list` | `{cursor?}` | `{lines: [{date, first_line}], next}` |
| `diary.get` | `{date}` | `{date, text, saved_at}` |
| `diary.save` | `{date, text}` | `{saved_at}` |
| `diary.unify` | `{own_pin, other_pin}` | `{}` |

Sự kiện: `diary_locked {reason}`, `data_changed {areas: ["diary"]}`. Chi tiết:
[../commands.md](../commands.md).

## Giao diện

- Desktop: menu "Nhật ký" `[data-id=menu-nhat-ky]`; các màn `trang-nhat-ky-thiet-lap`,
  `trang-nhat-ky-khoa`, `trang-nhat-ky`, `trang-nhat-ky-cu`, `trang-nhat-ky-cu-sua`.
- Điện thoại: Thêm → `[data-id=di-nhat-ky]`, cùng component, mở khoá ở số thứ 6; dòng phụ trên ô Thêm
  là "Chưa tạo mã PIN" / "Đang khóa" / "Đang mở" / "Cần mã khôi phục" / "Cần gộp nhật ký hai máy".
- Cài đặt: [settings.md](settings.md), mục `cd-bao-mat`.

## Kiểm thử

- Rust: [`crates/core/tests/diary_backup.rs`](../../../crates/core/tests/diary_backup.rs) —
  `ac_42_no_plaintext_and_auto_lock`, `ac_43_pin_delay_survives_restart`,
  `ac_44_diary_keeps_opened_date`, `p_10_diary_future_date_and_paging`, `ac_46_recovery_code_flow`,
  `ac_47_erase_needs_exact_phrase`, `ac_48_copied_files_stay_locked`; phần gộp/đồng bộ ở
  [`crates/core/tests/sync.rs`](../../../crates/core/tests/sync.rs) (`ac_51_both_diary_edits_kept`,
  `ac_56_both_diaries_paired_with_both_pins`, `diaries_created_offline_are_unified_later`); hợp đồng
  command ở `contract_diary_and_backup` trong
  [`crates/app/tests/contracts.rs`](../../../crates/app/tests/contracts.rs).
- UI: [`ui/src/tests/pages.test.ts`](../../../ui/src/tests/pages.test.ts) (gộp hai nhật ký, mã khôi
  phục), [`ui/src/tests/mobile.test.ts`](../../../ui/src/tests/mobile.test.ts) ("Diary on the phone").
- App thật: [verify diary.md](../../../.claude/skills/verify-self-manager/features/diary.md).

## Ghi chú

- Lần sai PIN thứ 5 vẫn trả "Sai mã PIN"; thời gian chờ chỉ hiện ở lần thử kế tiếp (hoặc khi tải lại
  trạng thái). UI đếm ngược "Vui lòng đợi N giây trước khi thử lại." và tắt nút "Mở khóa".
- `diary.unlock` thành công cũng đánh thức đồng bộ (`bump_changes`).
- Lỗi đã biết K-20 ([deviations.md](../deviations.md)): trên Windows `is_focused()` của tao trả `false` khi WebView
  giữ focus bàn phím, nên BR-DIA-12 tính cả lúc cửa sổ đang ở trước là "ở nền": sau 60 s kể từ lúc mở app, mở khoá xong
  khoảng một giây là khoá lại. Đây cũng là lý do verify từng thấy màn khoá sau "Tôi đã chép lại".
- Lệch spec gốc:
  - BR-17 yêu cầu Android chặn chụp màn hình/ảnh xem trước ở màn nhật ký: code chưa đặt `FLAG_SECURE`.
  - BR-17 nói "Windows DPAPI": code dùng Windows Credential Manager qua crate `keyring`.
  - Thêm trạng thái `needs_unify` và `diary.unify` (hai máy tự tạo nhật ký sau khi đã ghép) — spec
    gốc không có.
  - Gộp khi ghép máy hỏi PIN của **cả hai** máy, spec gốc BR-19 chỉ hỏi PIN máy quét.
  - Trang được ghép khi mở (`diary.get`), không phải khi mở khoá như BR-20 viết.
