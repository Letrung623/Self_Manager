---
summary: Chi tiết kỹ thuật của đồng bộ LAN — nội dung QR, TLS ghim fingerprint, mDNS, khung tin nhắn, phiên trao đổi, HLC và merge/repair. File con của sync-pairing.md.
code: [crates/core/src/sync/wire.rs, crates/core/src/sync/tls.rs, crates/core/src/sync/engine.rs, crates/core/src/sync/pairing.rs, crates/core/src/sync/merge.rs, crates/core/src/db.rs, crates/app/src/platform.rs]
tables: [paired_device, app_meta, "mọi bảng được sync"]
related: [sync-pairing.md, diary.md, backup.md]
---
# Giao thức đồng bộ (file con)

File này bổ sung [sync-pairing.md](sync-pairing.md); mã quy tắc `BR-SYN-*` nằm ở file chính.

## Nội dung mã QR

JSON gọn (tên ngắn để webcam laptop đọc được), sinh trong
[`pair_offer`](../../../crates/core/src/sync/pairing.rs), vẽ bằng crate `qrcode` mức sửa lỗi **L**
([`LocalQr`](../../../crates/core/src/platform/mod.rs)):

| Trường | Ý nghĩa |
|---|---|
| `v` | Phiên bản QR, hiện `1` |
| `device_id`, `name`, `type` | Danh tính máy hiện mã (`type`: `phone` trên Android, còn lại `computer`) |
| `fingerprint` | SHA-256 chứng chỉ TLS của máy hiện mã, hex chữ thường |
| `addresses` | ≤ 4 IPv4 private của máy (từ `if_addrs`, bỏ loopback/link-local) |
| `port` | Cổng TCP đang nghe |
| `token` | 32 byte ngẫu nhiên, base64url không padding |
| `expires_at` | ms UTC, bây giờ + 5 phút |

Không có địa chỉ nội bộ nào → `no_network`. Token được so sánh thời gian hằng (constant-time).

## TLS

- [`Identity`](../../../crates/core/src/sync/tls.rs): chứng chỉ tự ký `rcgen` cho tên
  `selfmanager.local`, tạo một lần, lưu trong kho khoá OS tên `tls_key` (độ dài chứng chỉ 4 byte
  big-endian ‖ chứng chỉ DER ‖ khoá PKCS#8). Fingerprint = SHA-256 của DER.
- Chỉ TLS 1.3, provider `ring` (không có trao đổi khoá hậu lượng tử; chấp nhận vì không ra internet).
- Bên quay số: verifier `Pinned` chỉ nhận chứng chỉ máy chủ có đúng fingerprint đã lưu/đọc từ QR; luôn
  gửi chứng chỉ client.
- Bên nghe: nhận mọi chứng chỉ client (`AnyClient`) để có fingerprint, rồi tự quyết: `Hello` chỉ được
  nhận khi cặp (fingerprint, `device_id`) có trong `paired_device` chưa gỡ; `PairRequest` chỉ cần token
  hợp lệ. Lúc ghép, máy hiện QR ghi lại fingerprint client của máy quét.

## Tìm nhau trên mạng

- mDNS ([`MdnsDiscovery`](../../../crates/app/src/platform.rs)): dịch vụ `_selfmanager._tcp.local.`,
  tên instance = 16 ký tự đầu của fingerprint, TXT `v=1`, `id=<16 ký tự đó>`. Chỉ lấy IPv4. Bỏ qua chính
  mình. Lỗi mDNS không chặn engine: vẫn dùng địa chỉ đã lưu. Tìm lại (tắt daemon cũ, mở daemon mới) khi IP nội bộ đổi,
  khi máy ngủ dậy, khi bấm "Đồng bộ ngay" và mỗi 120 giây nếu còn máy chưa nối.
- Android giữ Wi-Fi `MulticastLock` khi app đang mở hoặc khi đồng bộ nền chạy; thiếu nó thì nhiều máy không nhận được mDNS.
- Mọi địa chỉ biết được của máy kia được thử cùng lúc, mỗi địa chỉ tối đa 3 giây; cái nối được trước thắng.
- Không địa chỉ nào trả lời trong 1 giây → thử thêm mọi địa chỉ `.1`–`.254` cùng dải /24 với địa chỉ đã biết và với máy này
  (tối đa 4 dải), ở cổng đã biết của máy kia. Vẫn ghim fingerprint nên chỉ nối đúng máy đã ghép. Làm một lần khi engine
  khởi động, đổi mạng, ngủ dậy hoặc bấm "Đồng bộ ngay"; sau đó 10 phút mới thử lại. Cần vì mDNS thường không qua lại
  giữa băng 2.4G và 5G. Lúc ghép bằng QR thì không dò.
- Địa chỉ đã lưu: `app_meta.peer_address:<device_id>` = IP mà máy kia nối từ đó + cổng nó khai báo.
- Cổng: dùng lại `app_meta.sync_port` của lần trước để máy kia quay lại không cần mDNS; bận thì lấy cổng
  ngẫu nhiên rồi lưu lại. Nghe trên `0.0.0.0` (IPv4).

## Khung tin nhắn

[`wire.rs`](../../../crates/core/src/sync/wire.rs): mỗi tin = độ dài 4 byte big-endian + JSON UTF-8,
tối đa 4 MiB; vượt hoặc JSON hỏng → đóng kết nối. Tin có trường `type`:

| `type` | Nội dung | Dùng khi |
|---|---|---|
| `hello` | `who {sync_version, device_id, name, device_type, port, ping_s}`, `clock` (ms), `received_seq` | Mở phiên |
| `secrets` | `secrets` = map id → base64 secret | Gửi secret nhật ký/AI |
| `batch` | `rows[]`, `up_to_seq`, `last` | Gửi thay đổi, nhóm ~1 MiB |
| `ack` | `seq` | Đã merge xong tới `seq` |
| `ping` | – | Giữ kết nối |
| `error` | `code`: `version`, `clock`, `untrusted`, `token`, `rows` | Từ chối |
| `pair_request` | `who`, `token` | Máy quét mở lời ghép |
| `pair_offer` | `who`, `diary?` = `{key: hàng diary_key, secret}` | Máy hiện QR trả lời |
| `pair_commit` / `pair_done` | – | Hai bước chốt ghép |

`TableRow` = `{table, row}`; `row` là object JSON của mọi cột, BLOB ở dạng hex, `versions` là object.

## Ghép (chuỗi tin)

1. B nối cùng lúc tới các địa chỉ trong QR (mỗi địa chỉ chờ tối đa 3 giây), ghim `fingerprint` của QR.
2. B → `pair_request {who, token}`. A kiểm `sync_version` (sai → `error version`), tiêu token (sai/hết
   hạn → `error token`), từ chối `device_id` rỗng, của chính A, hay dài hơn 120 ký tự.
3. A → `pair_offer {who, diary}` (khoá nhật ký primary + device secret, nếu A có). B chờ tối đa 10 giây;
   `who.device_id` phải trùng QR.
4. Nếu cần gộp nhật ký: B giữ kết nối (tối đa 5 phút) chờ `pair.resolveDiary`. A chờ `pair_commit` tối
   đa 5 phút.
5. B lưu `paired_device` + địa chỉ, gửi `pair_commit`, chờ `pair_done` (10 giây) rồi mới commit DB.
   A nhận `pair_commit` → lưu `paired_device` (xoá hàng cũ trùng fingerprint hoặc `device_id`) → gửi
   `pair_done`. Cả hai gọi quay số ngay.

## Phiên đồng bộ

1. Bên quay số gửi `hello` với `received_seq` = phần của máy kia mà mình đã merge; bên nghe kiểm tin
   cậy, trả `hello` của mình.
2. Mỗi bên kiểm `sync_version` và lệch giờ (|clock − now| > 3 600 000 ms). Có lỗi → ghi `problem`, gửi
   `error version`/`error clock`, đóng.
3. Hai kết nối song song giữa cùng cặp máy: cả hai giữ kết nối do máy có `device_id` nhỏ hơn mở,
   trừ khi kết nối cũ đã im lặng quá nửa hạn im lặng: khi đó cái mới thay nó.
4. Vòng lặp: mỗi khi có thay đổi cục bộ (và một lần ngay đầu phiên) → gửi `secrets` nếu khác lần trước,
   rồi xuất mọi hàng có `local_seq > sent` (lần đầu `sent = received_seq` của máy kia) thành các
   `batch`. Nếu máy kia báo `received_seq` lớn hơn bộ đếm của mình (nó từng gặp bản cũ của máy này, ví
   dụ sau khôi phục) thì gửi lại từ 0.
   Ảnh ghi chú (`note_image`) đi sau các dòng khác, mỗi ảnh một `batch` riêng `last: true`, đọc từ DB lúc gửi để không giữ hết
   trong RAM. Khi còn ảnh chưa gửi, `up_to_seq` giữ số cũ; chỉ `batch` cuối mang số mới, nên đứt giữa chừng thì lần sau gửi lại
   đủ. Ảnh vừa nhận từ máy kia không bị gửi ngược lại.
5. Nhận `batch`: gom tới khi `last` → merge trong một transaction, cập nhật `received_seq`,
   `last_synced_at` → nhận `secrets` → gửi `ack`. Dữ liệu không hợp lệ (`VALIDATION`) → gửi `error rows`,
   đóng, báo `bad_data`; lỗi khác chỉ đóng để nối lại. Trong lúc merge vẫn gửi `ping`.
6. Nhận `ack`: cập nhật `acked_seq`; khi đã xác nhận hết phần đã gửi, kết nối là "in sync".
7. `ping` mỗi 5 giây. 20 giây không nghe gì (45 giây nếu máy kia là bản cũ, không khai `ping_s` ≤ 5) → `peer_unreachable`, đóng. Gửi bị nghẽn quá 45 giây cũng
   đóng. Đọc và ghi chạy song song nên hai máy cùng gửi không khoá nhau.

Giới hạn khác: bên nghe chỉ nhận kết nối từ địa chỉ nội bộ, tối đa 16 kết nối chưa xác thực cùng lúc,
TLS bắt tay và tin đầu phải xong trong 10 giây.

## HLC và stamp

[`make_stamp`](../../../crates/core/src/db.rs): stamp = `<wall 16 chữ số>:<change_counter 10 chữ
số>:<device_id>`, so sánh như chuỗi. `wall = max(now, hlc_wall)`; merge xong thì `hlc_wall` = wall lớn
nhất đã thấy + 1. Nhờ vậy sửa sau khi đã đọc giá trị của máy khác luôn thắng, dù đồng hồ lệch.
`change_counter` (`app_meta`) tăng ở mỗi lần ghi; `local_seq` của hàng = giá trị lúc ghi, dùng để
xuất phần chưa gửi.

## Merge

[`merge_rows`](../../../crates/core/src/sync/merge.rs), dùng chung cho đồng bộ và khôi phục sao lưu:

1. Bảng theo thứ tự cha trước con: `setting`, `category`, `goal`, `roadmap_item`, `timetable`,
   `event`, `task`, `small_task`, `daily_completion`, `focus_session`, `penalty_event`, `diary_key`,
   `diary_entry`, `note_image`, `note`, `ai_key`. Khoá ngoại được hoãn tới cuối transaction.
2. Kiểm hàng: `id` 1–200 ký tự, thời gian là số nguyên, `updated_by` là chuỗi, cột đúng kiểu, BLOB là
   hex hợp lệ, `versions` hợp lệ. Sai → `VALIDATION` "Dữ liệu nhận được không hợp lệ", huỷ cả lô.
3. Hàng chưa có → ghi nguyên. Hàng đã có → so từng **đơn vị**: mặc định mỗi cột một đơn vị, thêm
   `deleted_at`; `penalty_event` gộp `state`+`served_at`; `diary_key` có `status` và nhóm `pin_wrap`
   (`pin_wrap`, `recovery_wrap`, `kdf`); `diary_entry` và `ai_key` cả hàng là một đơn vị.
   `note` cũng cả hàng, nhưng dùng `seen` để nhận ra hai lần sửa riêng và giữ cả hai ([notes.md](notes.md)).
   Riêng `color` của `note` có stamp riêng; hàng không có cột này (app 0.6.0) thì bỏ qua stamp đó.
4. Đơn vị có hạng thắng trước stamp: `penalty_event.state` `served` > `voided` > còn lại;
   `diary_key.status` `erased` > `retired` > `active`. Cùng hạng → stamp lớn hơn thắng. Stamp bằng nhau →
   bản có nhiều cột khác NULL hơn thắng (bản sao lưu không có `pin_wrap`).
5. `created_at` lấy nhỏ nhất; `updated_at`/`updated_by` suy từ stamp lớn nhất (`note`: từ stamp của chữ). Stamp của khoá lạ (từ
   bản cũ hơn) vẫn được hợp vào.

### Repair sau merge

Chỉ chạy khi có gì thay đổi; dùng `stamp_update` nên kết quả cũng đồng bộ đi:

1. Đầu việc trùng tên (không phân biệt hoa thường): giữ cái cũ nhất, trỏ `event`/`roadmap_item` sang
   nó, xoá mềm cái còn lại. Đầu việc đã xoá mà còn được sự kiện/lộ trình sống dùng → hồi sinh (hoặc trỏ
   sang cái cùng tên còn sống).
2. Con của cha đã xoá bị xoá theo: `goal` (2 vòng, đủ 3 cấp), `event` của TKB hoặc lộ trình đã xoá.
3. Buổi Lộ trình tự xếp vượt `priority` trong cùng TKB: giữ các buổi cũ nhất, xoá phần thừa.
4. TKB đang dùng bị xoá → chọn TKB sống mới tạo nhất (hoặc không có).
5. Khoá nhật ký `erased`: xoá `pin_wrap`, `recovery_wrap` và nonce/ciphertext của mọi trang thuộc nó
   (không stamp — máy nào cũng làm giống nhau).
6. Đổi `setting.timer_mode` → áp vào `timer_state.mode` nếu đồng hồ đang `idle`.

Sau transaction: `run_scheduler`, `void_unearned_penalties`, khoá nhật ký nếu khoá đang mở không còn là
primary, phát `data_changed` với các vùng bị đổi.
