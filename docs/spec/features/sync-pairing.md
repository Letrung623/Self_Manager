---
summary: Ghép hai máy bằng mã QR dùng một lần rồi đồng bộ trực tiếp qua mạng LAN, TLS 1.3 hai chiều ghim fingerprint, merge theo từng trường bằng HLC.
code: [crates/core/src/sync/pairing.rs, crates/core/src/sync/engine.rs, crates/core/src/sync/merge.rs, crates/core/src/sync/tls.rs, crates/core/src/sync/wire.rs, crates/core/src/sync/log.rs, crates/app/src/platform.rs, ui/src/components/DevicePairing.svelte, ui/src/components/BackgroundSyncSettings.svelte, ui/src/lib/qr.ts, ui/src/lib/nativeScan.ts]
tables: [paired_device, app_meta, diary_key, "mọi bảng được sync"]
related: [sync-protocol.md, diary.md, backup.md, mobile-android.md, settings.md, ../data-model.md, ../architecture.md]
---
# Ghép máy & đồng bộ

## Mục đích

Một người có nhiều máy (laptop, điện thoại) giữ cùng một bộ dữ liệu mà không cần server, tài khoản hay
internet. Ghép một lần bằng QR, sau đó hai máy cùng Wi-Fi và cùng mở app thì tự đồng bộ hai chiều.
Chi tiết giao thức, TLS và thuật toán merge: [sync-protocol.md](sync-protocol.md).

## Hành vi

### Hiện mã QR (máy A)

1. Cài đặt → "Đồng bộ thiết bị" (`[data-id=cd-dong-bo]`) → "Hiện mã QR" (`[data-id=cd-hien-qr]`).
2. UI gọi `pair.offer`. Core khởi động sync engine nếu chưa chạy (mở cổng TCP, quảng bá mDNS), tạo
   token ngẫu nhiên 32 byte (base64url), hạn 5 phút, vẽ QR SVG.
3. QR hiện nhỏ ở `[data-id=cd-ma-qr]` và lớn trong hộp `[data-id=o-ma-qr-lon]` "Mã QR của máy này"
   ("Trên máy kia: Cài đặt → Quét mã QR. Mã tự đổi sau vài phút và chỉ dùng được một lần.").
4. UI tự xin mã mới 10 giây trước khi hết hạn (tối thiểu sau 1 giây). "Ẩn mã" hoặc rời trang →
   `pair.stopOffer` huỷ mọi token đang mở.
5. Khi danh sách máy đã ghép có máy mới trong lúc đang hiện mã → toast "Đã ghép đôi với <tên>", ẩn mã.

### Quét mã (máy B)

1. "📷 Quét mã QR" (`[data-id=cd-quet-qr]`) → hộp `[data-id=o-quet-qr]` "Quét mã QR".
2. Windows: mở webcam (`facingMode: environment`, rộng ~1280), cứ 200 ms đọc một khung bằng `jsQR`
   (ảnh thu nhỏ để cạnh dài ≤ 1600 px). Không có camera → "Không dùng được camera trên máy này. Hãy bấm
   “Hiện mã QR” ở đây rồi dùng máy kia quét, hoặc chọn ảnh chụp mã QR.".
3. Android: dùng trình quét hệ thống (plugin `barcode-scanner`, xin quyền camera nếu chưa có). Lỗi →
   "Chưa quét được mã. Hãy bấm Quét lại, hoặc chọn ảnh chụp mã QR."; nút `[data-id=qr-quet-lai]`.
4. Cả hai: "Chọn ảnh mã QR" đọc QR từ file ảnh ("Không thấy mã QR trong ảnh này." / "Không mở được ảnh
   này.").
5. Đọc được → "Đang kết nối…" → `pair.accept {qr}`. Lỗi hiện trong hộp, chờ 2,5 giây rồi mới thử lại
   cùng mã.
6. Thành công (`state: paired`) → đóng hộp, toast "Đã ghép đôi với <tên>". Hai máy lập tức nối và trao
   đổi toàn bộ dữ liệu.

### Hai máy đều có nhật ký (gốc BR-19)

1. Nếu cả B và A đều có nhật ký với khoá khác nhau, `pair.accept` trả `state: diary_pins_required`
   và giữ kết nối chờ tối đa 5 phút.
2. B hiện `[data-id=o-gop-nhat-ky]` "Cả hai máy đều có nhật ký": "PIN nhật ký máy này", "PIN nhật ký
   của <tên A>", nút "Gộp và ghép đôi" / "Hủy".
3. `pair.resolveDiary` kiểm hai PIN như một lần thử (bộ đếm `pin` của B). Sai → báo lỗi, giữ kết nối để
   thử lại. Đúng → B chuyển mã mọi trang của mình sang khoá của A, khoá cũ của B thành `retired`, lưu
   device secret của A, lưu máy đã ghép, khoá nhật ký của B (`keys_changed`). Từ đó cả hai dùng PIN A.
4. "Hủy" / Escape / đóng → `pair.cancel`; không máy nào thay đổi.
5. Chỉ một máy có nhật ký: không hỏi gì; máy kia nhận khoá và device secret qua lần đồng bộ đầu.

### Đồng bộ tự động

- App khởi động: nếu có ít nhất một máy đã ghép (chưa gỡ) thì bật engine; chưa ghép thì không mở cổng.
- Engine quay số tới mọi máy đã ghép mỗi 5 giây (hoặc ngay khi có tín hiệu), dùng địa chỉ tìm được qua
  mDNS và địa chỉ của lần kết nối trước. Nối được → gửi thay đổi, nhận thay đổi, rồi tiếp tục đẩy thay
  đổi mới ngay khi có cho tới khi mất kết nối.
- Mạng đổi (đổi Wi-Fi, có IP mới) hoặc máy vừa ngủ dậy (đồng hồ nhảy quá 30 giây giữa hai vòng) → bỏ các kết nối
  cũ, tìm lại máy kia và nối lại ngay. Còn máy chưa nối được thì cứ 2 phút tìm lại một lần.
- Hai băng tần 2.4G và 5G cùng tên Wi-Fi: nhiều router không chuyển mDNS giữa hai bên. Địa chỉ đã biết không trả lời
  thì app tự thử các địa chỉ cùng dải ([sync-protocol.md](sync-protocol.md#tìm-nhau-trên-mạng)). Router chặn hẳn hai máy
  nối với nhau (AP isolation, mạng khách) thì không nối được.
- Nút "Đồng bộ ngay" (`[data-id=cd-dong-bo-ngay]`, chỉ hiện khi đã ghép máy) → `sync.allowNetwork` rồi `sync.now`:
  nối lại từ đầu, chờ tối đa 8 giây, toast "Đã đồng bộ" / "Đã kết nối, đang đồng bộ tiếp" / lý do chưa nối được.
- "Nhật ký đồng bộ" (`[data-id=cd-nhat-ky-dong-bo]`): các lần kết nối, nhận dữ liệu, mất kết nối và lỗi trên máy này, mới
  nhất ở trên; "Sao chép" (`[data-id=cd-chep-nhat-ky]`) chép cả danh sách ra clipboard.
- Android 17 trở lên: app phải có quyền mạng nội bộ (`ACCESS_LOCAL_NETWORK`). Hỏi khi mở app nếu đã ghép máy, trước khi
  hiện hoặc quét QR, và khi bấm "Đồng bộ ngay". Bản Android cũ hơn không hỏi.
- Chip trạng thái: desktop `[data-id=trang-thai-dong-bo]` "Đã đồng bộ" / "Đang đồng bộ" / "Mất kết nối"
  / "Chưa ghép máy"; điện thoại hiện chữ thường trong header.
- Android tắt màn hình: chỉ còn đồng bộ khi bật "Đồng bộ cả khi tắt màn hình" — xem
  [mobile-android.md](mobile-android.md).

### Quản lý máy

- Mỗi máy đã ghép một dòng `[data-id=tb-<device_id>]`: 📱/💻, tên, "Đang kết nối"/"Mất kết nối" ·
  "đồng bộ lần cuối <HH:MM hoặc ngày>" ("chưa có" nếu chưa bao giờ).
- "Gỡ" → hỏi "Gỡ ghép đôi" — "Ngừng đồng bộ với “<tên>”? Mỗi máy vẫn giữ nguyên dữ liệu đang có." →
  `pair.revoke` → toast "Đã gỡ ghép đôi".
- "Tên máy này" (`[data-id=cd-ten-may]`, tối đa 60 ký tự) + "Đổi tên"/Enter → `device.rename` → toast
  "Đã đổi tên máy". Tên mặc định: `COMPUTERNAME` (Windows) hoặc "Điện thoại Android".

## Quy tắc

- **BR-SYN-01 (gốc BR-21)** Chỉ địa chỉ không thể nằm trên internet: IPv4 private / link-local /
  loopback; IPv6 loopback / unique-local / link-local (kể cả IPv4-mapped). Áp dụng cho địa chỉ trong
  QR, địa chỉ mDNS, địa chỉ đã lưu và kết nối đến. Không relay, không STUN/TURN, không cloud.
- **BR-SYN-02 (gốc BR-21)** QR chứa token dùng **một lần**, hạn 5 phút. Token bị tiêu ngay khi được
  trình ra, kể cả khi ghép không xong. QR có tối đa 4 địa chỉ IPv4 nội bộ của máy hiện mã.
- **BR-SYN-03 (gốc BR-21)** Mọi kết nối là TLS 1.3 hai chiều với chứng chỉ tự ký; tin nhau **chỉ** bằng
  SHA-256 fingerprint của chứng chỉ trao qua QR. Máy chưa ghép, đã gỡ, hoặc fingerprint/device_id
  không khớp → bị từ chối (`untrusted`) và không nhận được dữ liệu nào.
- **BR-SYN-04 (gốc BR-19)** Ghép khi cả hai có nhật ký: máy hiện QR giữ khoá và PIN; máy quét nhập PIN
  của cả hai, chuyển mã trang của mình. Hủy thì không đổi gì.
- **BR-SYN-05 (gốc BR-20)** Đồng bộ mọi bảng dữ liệu chung (xem [../data-model.md](../data-model.md));
  không đồng bộ `timer_state`, `paired_device`, `app_meta`, `pin_attempt`. Merge theo từng trường: giá
  trị có stamp HLC lớn hơn thắng; xoá (tombstone `deleted_at`) cũng là một trường. Kết quả giống nhau
  trên mọi máy bất kể thứ tự nhận. Chi tiết: [sync-protocol.md](sync-protocol.md#merge).
- **BR-SYN-06 (gốc BR-20)** Sau merge chạy "repair" để giữ bất biến: gộp đầu việc trùng tên vào cái cũ
  nhất, hồi sinh đầu việc còn được dùng, xoá con của cha đã xoá, cắt buổi Lộ trình thừa, chọn lại TKB
  đang dùng nếu nó bị xoá, xoá sạch bản mã của khoá nhật ký `erased`. Sau đó chạy scheduler và huỷ các
  hình phạt không còn đáng (gốc BR-05, xem [penalties.md](penalties.md)).
- **BR-SYN-07 (gốc BR-20)** Nhật ký sửa cùng ngày trên hai máy: giữ cả hai bản (xem
  [diary.md](diary.md), BR-DIA-10).
- **BR-SYN-08 (gốc BR-21)** Ghép với một máy chung là đủ: dữ liệu đi qua máy trung gian tới máy khác.
- **BR-SYN-09 (gốc UC-18 E2)** Khác `sync_version` (hiện là 1) → không áp dụng gì, báo "Hãy cập nhật app
  trên máy kia". QR có `v` khác 1 cũng vậy.
- **BR-SYN-10** Đồng hồ hai máy lệch nhau quá 1 giờ → không trao đổi gì cho tới khi chỉnh lại giờ.
- **BR-SYN-11 (gốc UC-18 E1)** Một lần gửi chỉ được merge khi nhận đủ mọi batch của nó (`last: true`),
  trong một transaction; đứt giữa chừng thì không áp dụng phần dở, lần sau gửi lại.
- **BR-SYN-12 (gốc BR-17)** Device secret của nhật ký (và khoá AI, xem [ai-reading.md](ai-reading.md))
  chỉ đi trong kênh TLS tới máy đã ghép; máy nhận chỉ lưu secret khớp `secret_id` mà mình chưa có.
- **BR-SYN-13 (gốc UC-17 E4)** Gỡ: đặt `revoked_at` (hàng vẫn còn), cắt kết nối ngay; mỗi máy giữ dữ
  liệu của mình. Máy bên kia sẽ thấy "Mất kết nối" kèm sự cố `not_paired`. Ghép lại bằng QR thì ghi đè hàng cũ.

- **BR-SYN-14** Nhật ký đồng bộ chỉ nằm trên máy (`app_meta.sync_log`), giữ 100 mục mới nhất, không chứa nội dung dữ liệu.
  Mục giống hệt (cùng máy, loại, lý do) trong 10 phút được gộp thành một mục có số lần.
- **BR-SYN-15** Máy kia gửi dữ liệu không đọc được → không áp dụng gì, ngừng gọi máy đó 60 giây (bấm "Đồng bộ ngay" thì
  gọi lại luôn).

## Trạng thái & lỗi

`sync.status` → `{state, this_device_name, devices[], problem, problem_device_id}`.

| `state` | Khi nào |
|---|---|
| `unpaired` | Không có máy nào đã ghép |
| `disconnected` | Có máy đã ghép nhưng không máy nào đang nối |
| `syncing` | Có kết nối mà chưa được xác nhận hết phần đã gửi |
| `synced` | Mọi kết nối đã xác nhận hết |

| `problem` | Chữ trên UI (`[data-id=cd-su-co-dong-bo]`) |
|---|---|
| `no_network` | "Máy này chưa có mạng nội bộ. Hãy kết nối Wi-Fi." |
| `peer_unreachable` | "Hai máy phải chung Wi-Fi và cùng mở app. Nếu đã đủ cả hai mà vẫn không nối được, router có thể đang chặn các máy thấy nhau: hãy tắt “AP isolation” (hoặc “mạng khách”) trong cài đặt router." |
| `version_mismatch` | "Hãy cập nhật app trên máy kia." |
| `clock_skew` | "Đồng hồ hai máy lệch nhau quá 1 giờ. Hãy chỉnh lại giờ rồi đồng bộ sẽ tự chạy tiếp." |
| `permission_needed` | "Điện thoại đang chặn app dùng mạng nội bộ. Bấm “Đồng bộ ngay” rồi chọn Cho phép. Nếu không thấy hỏi, hãy bật quyền “Thiết bị ở gần” cho Self Manager trong cài đặt điện thoại." |
| `not_paired` | "Máy kia đã gỡ ghép đôi với máy này. Hãy bấm Gỡ ở đây rồi quét lại mã QR." |
| `bad_data` | "Hai máy không đọc được dữ liệu của nhau. Hãy cập nhật app trên cả hai máy lên bản mới nhất." |

Chỉ báo sự cố của máy đang mất kết nối; khi đã có máy nối được thì bỏ qua `no_network` /
`peer_unreachable`. Gợi ý mạng bị chặn: đoạn mô tả cạnh QR nói "Windows có thể hỏi quyền mạng: hãy chọn
cho phép ở mạng riêng (Private).".

| Mã | `reason` | Thông báo |
|---|---|---|
| `NETWORK` | `no_network` | "Máy này chưa vào mạng Wi-Fi hay mạng nội bộ nào" (`pair.offer`) |
| `NETWORK` | `peer_unreachable` | "Hai máy phải chung Wi-Fi và cùng mở app" |
| `NETWORK` | `connection_lost` | "Mất kết nối với máy kia" |
| `NETWORK` | `listen_failed`, `tls_setup_failed`, `qr_failed` | "Không mở được kết nối mạng nội bộ", "Không tạo được kết nối an toàn", "Không tạo được mã QR" |
| `VALIDATION` | `foreign_qr` | "Đây không phải mã QR của Self Manager" |
| `VALIDATION` | `expired_qr` | "Mã QR đã hết hạn, hãy quét mã mới" |
| `VALIDATION` | `own_qr` | "Đây là mã QR của chính máy này" |
| `VALIDATION` | `foreign_address` | "Mã QR này không thuộc mạng nội bộ" |
| `VERSION` | `sync_version_mismatch` | "Hãy cập nhật app trên máy kia" |
| `AUTH_FAILED` | `pairing_token_refused` | "Mã QR đã dùng hoặc hết hạn, hãy quét mã mới" |
| `AUTH_FAILED` | `wrong_pin` | "Một trong hai mã PIN không đúng" |
| `NOT_FOUND` | `pairing_not_found` | "Lần ghép này đã hết hạn, hãy quét lại mã QR" / "Không có lần ghép nào đang chờ" |
| `NOT_FOUND` | `device_not_found` | "Không tìm thấy thiết bị này" (`pair.revoke` máy đã gỡ) |

Ở hộp gộp nhật ký, lỗi `NOT_FOUND`/`NETWORK` được nối thêm " Hãy hủy và quét lại mã mới.". UI kiểm
trước: "Mã PIN phải gồm 6 chữ số".

## Dữ liệu

| Nơi | Nội dung |
|---|---|
| `paired_device` | `device_id`, `name`, `type` (`phone`/`computer`), `fingerprint` (UNIQUE), `paired_at`, `last_synced_at`, `received_seq`, `acked_seq`, `revoked_at` |
| `app_meta` | `sync_port`, `peer_address:<device_id>`, `sync_log`, `change_counter`, mốc HLC, `device_id`, `device_name`, `background_sync` |
| Kho khoá OS | `tls_key` = chứng chỉ + khoá riêng TLS của máy |
| Mọi bảng sync | `versions` (JSON trường → stamp), `local_seq`, `deleted_at` |

## Commands

| Command | Input | Output |
|---|---|---|
| `pair.offer` | – | `{qr_svg, expires_at}` |
| `pair.stopOffer` | – | `{}` |
| `pair.accept` | `{qr}` | `{pairing_id, state: paired \| diary_pins_required, device}` |
| `pair.resolveDiary` | `{pairing_id, own_pin, other_pin}` | `Device` |
| `pair.cancel` | `{pairing_id}` | `{}` |
| `pair.revoke` | `{device_id}` | `{}` |
| `sync.status` | – | `SyncStatus` |
| `sync.now` | – | `SyncStatus` sau khi nối lại |
| `sync.log` | – | `{entries: SyncLogEntry[]}` |
| `sync.allowNetwork` | – | `{allowed}`; Windows luôn `true` |
| `device.rename` | `{name}` | `SyncStatus` |
| `backgroundSync.status` / `backgroundSync.set` | – / `{enabled}` | `{available, enabled}` |

Sự kiện: `sync_status_changed {status}` (chỉ khi khác lần trước), `data_changed {areas}` sau merge.

## Giao diện

- Component [`DevicePairing.svelte`](../../../ui/src/components/DevicePairing.svelte) trong Cài đặt
  (desktop và điện thoại, Thêm → Cài đặt). QR SVG do core máy này vẽ, chèn bằng `{@html}`.
- Desktop và điện thoại khác nhau ở cách quét (webcam + `jsQR` vs trình quét hệ thống) và mục "Đồng bộ
  nền" chỉ có trên Android ([`BackgroundSyncSettings.svelte`](../../../ui/src/components/BackgroundSyncSettings.svelte)).
- Escape đóng hộp QR lớn, hộp quét, và huỷ hộp gộp nhật ký.

## Kiểm thử

- Rust: [`crates/core/tests/sync.rs`](../../../crates/core/tests/sync.rs) — `ac_49_two_devices_identical`,
  `ac_50_field_level_merge`, `ac_51_both_diary_edits_kept`, `ac_52_late_sync_voids_penalty`,
  `ac_53_and_p_11_untrusted_peers_refused`, `ac_55_clock_skew_applies_nothing_until_fixed`,
  `ac_55_interrupted_transfer`, `ac_56_both_diaries_paired_with_both_pins`,
  `diaries_created_offline_are_unified_later`, `changes_travel_through_a_common_device`,
  `p_12_three_device_convergence`, `sync_now_reconnects_and_the_log_tells_what_happened`,
  `a_peer_with_a_new_address_is_found_without_discovery`; `contract_pairing` trong
  [`crates/app/tests/contracts.rs`](../../../crates/app/tests/contracts.rs).
- UI: [`ui/src/tests/mobile.test.ts`](../../../ui/src/tests/mobile.test.ts) ("QR pairing on the phone",
  "Background sync switch").
- App thật: [verify device-pairing.md](../../../.claude/skills/verify-self-manager/features/device-pairing.md),
  phần widget/đồng bộ nền và ghép với emulator trong
  [verify phone-shell.md](../../../.claude/skills/verify-self-manager/features/phone-shell.md).

## Ghi chú

- Engine chỉ chạy khi cần: lần đầu `pair.offer`/`pair.accept`, hoặc lúc khởi động khi đã có máy ghép.
  Gỡ máy cuối cùng không tắt engine trong phiên đó.
- Lệch spec gốc:
  - BR-19: máy quét phải nhập PIN của **cả hai** máy (spec gốc: chỉ PIN của mình).
  - BR-20 nói "flag overlapping events `needs_review`" khi merge: `repair` không làm việc này.
  - BR-20: nhật ký hai bản được ghép khi mở trang, không phải khi mở khoá.
  - UC-18 nói Android chỉ đồng bộ khi ở foreground hoặc đang chạy timer: code thêm công tắc đồng bộ nền
    (foreground service).
  - Thêm điều kiện lệch giờ > 1 giờ (`clock_skew`) — spec gốc không có.
  - BR-21 nói "Any number of devices": đúng, nhưng QR chỉ mang tối đa 4 địa chỉ.
