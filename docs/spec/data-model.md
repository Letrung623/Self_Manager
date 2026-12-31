---
summary: Toàn bộ bảng SQLite (migrations 0001–0009), cột chung để đồng bộ, bảng nào sync / backup / chỉ ở máy, khoá trong kho bí mật của OS, quy ước thời gian và ID, cách chạy migration.
code: [migrations/0001_init.sql, migrations/0002_ai.sql, migrations/0003_ai_undo.sql, migrations/0004_timer_day.sql, migrations/0005_theme.sql, migrations/0006_note.sql, migrations/0007_note_image.sql, migrations/0008_note_file.sql, migrations/0009_note_color.sql, crates/core/src/db.rs, crates/core/src/sync/merge.rs, crates/core/src/backup/mod.rs, crates/core/src/settings/mod.rs]
related: [architecture.md, commands.md, overview.md]
---
# Mô hình dữ liệu

Một file SQLite `selfmanager.db` trong thư mục dữ liệu của app (Windows:
`%APPDATA%\app.selfmanager.desktop\`). Schema nằm trong
[`migrations/0001_init.sql`](../../migrations/0001_init.sql) và
[`migrations/0002_ai.sql`](../../migrations/0002_ai.sql).

## Sơ đồ quan hệ

```mermaid
erDiagram
  goal ||--o{ goal : "cha của"
  goal ||--o{ task : "source_goal_id"
  task ||--o{ penalty_event : "task_id"
  small_task ||--o{ penalty_event : "small_task_id"
  small_task ||--o{ daily_completion : "small_task_id"
  small_task ||--o{ focus_session : "small_task_id"
  timetable ||--o{ event : "timetable_id"
  category ||--o{ event : "category_id"
  category ||--o{ roadmap_item : "category_id"
  roadmap_item ||--o{ event : "roadmap_item_id"
  diary_key ||--o{ diary_entry : "key_id"
```

Mọi khoá ngoại là `ON DELETE RESTRICT`; app không xoá cứng hàng của bảng đồng bộ nên ràng buộc
này chỉ là lưới an toàn.

## Cột chung của bảng đồng bộ

Mọi bảng đồng bộ có 7 cột đầu giống nhau:

| Cột | Kiểu | Nghĩa |
|---|---|---|
| `id` | TEXT PK | UUIDv7, hoặc id cố định (xem [Quy ước ID](#quy-ước-id)) |
| `created_at` | INTEGER | ms UTC lúc tạo |
| `updated_at` | INTEGER | ms UTC lần sửa cuối |
| `updated_by` | TEXT | `device_id` của máy sửa cuối |
| `deleted_at` | INTEGER NULL | Bia mộ (tombstone): khác NULL nghĩa là đã xoá |
| `versions` | TEXT JSON | Map `tên cột → stamp` của lần ghi cuối từng cột |
| `local_seq` | INTEGER | Giá trị `change_counter` lúc ghi; sync gửi các hàng có `local_seq` lớn hơn mốc máy kia đã nhận |

**Stamp** là chuỗi đồng hồ logic lai (HLC) `<wall 16 số>:<seq 10 số>:<device_id>`, so sánh như chữ
([`make_stamp`](../../crates/core/src/db.rs)). Phần wall không bao giờ lùi sau một stamp máy này đã
tạo hoặc đã gộp (`hlc_wall` trong `app_meta`). Khi gộp, mỗi cột giữ giá trị có stamp lớn hơn; một số
bảng gộp theo cả cụm cột (xem `features/sync-pairing.md`).

**Xoá** trên UI là đặt `deleted_at` (xoá mềm). Không có `DELETE` trên bảng đồng bộ. Ngoại lệ:
"xoá nhật ký" làm trống `nonce`/`ciphertext` nhưng giữ hàng.

## Bảng đồng bộ

Thứ tự dưới đây là thứ tự gửi khi sync (cha trước con), lấy từ `TABLES` trong
[`merge.rs`](../../crates/core/src/sync/merge.rs). Cột "Vùng" là `areas` trong sự kiện `data_changed`.

| Bảng | Vùng | Mục đích | Cột chính (ngoài cột chung) |
|---|---|---|---|
| `setting` | settings | Một hàng cho mỗi khoá cài đặt, gộp độc lập | `value` (TEXT JSON). `id` = tên khoá |
| `category` | timetable | Đầu việc dùng chung mọi TKB | `name` (1–100), `color` (1–9 → lớp CSS `dm-1`..`dm-9`) |
| `goal` | goals | Cây mục tiêu | `level` (`year`/`quarter`/`week`), `parent_id` (NULL khi và chỉ khi `year`), `title` (1–300), `achieved_at`, `position` |
| `roadmap_item` | roadmap | Việc dài hạn | `title` (1–200), `priority` (1–3 = số buổi/tuần), `session_minutes` (30–240, bội 15), `category_id` (bắt buộc) |
| `timetable` | timetable | Một thời khoá biểu | `name` (1–100). TKB đang dùng ghi ở setting `active_timetable_id` |
| `event` | timetable | Một khối trong TKB | `timetable_id`, `category_id` (NULL được, khi nhập chưa đủ), `weekday` (1–7), `start_min`/`end_min` (0–1800), `note` (≤200), `source` (`manual`/`import`/`roadmap`), `roadmap_item_id` (bắt buộc khi và chỉ khi `source = roadmap`), `needs_review` (0/1) |
| `task` | tasks | Việc Actually Output | `title` (1–200), `quadrant` (`inbox` mặc định, `deadline`, `important`, `minor`, `delegated`), `due_at`, `link` (≤2000), `note` (≤10000), `reward`/`penalty` (≤300), `delegate_name` (≤100), `auto_pushed_from` (ô bị đẩy đi khi việc ở `deadline`; bằng chính `quadrant` = người dùng giữ việc lại ô đó) (`important`/`minor`), `position`, `completed_at`, `completed_from`, `source_goal_id` |
| `small_task` | pomodoro | Việc nhỏ trong danh sách Pomodoro | `title` (1–200), `position`, `repeats_daily` (0/1), `reward`/`penalty` (≤300), `penalty_rev` (tăng khi sửa chữ phạt, vào id phạt), `created_on`, `deleted_on` (ngày local) |
| `daily_completion` | pomodoro | Một lần tích việc nhỏ trong một ngày | `small_task_id`, `date`, `done_at`. Bỏ tích = xoá mềm |
| `focus_session` | pomodoro | Một phiên tập trung đã xong | `ended_at`, `date`, `minutes` (1–180), `small_task_id`, `small_task_title` (bản chụp tên) |
| `penalty_event` | penalties | Một hình phạt phát sinh | `kind` (`task_default`, `task_own`, `pomodoro_default`, `small_task_own`), `task_id`, `small_task_id`, `source_title`, `text` (bản chụp), `due_at`, `for_date`, `state` (`pending`/`served`/`voided`), `served_at` |
| `diary_key` | diary | Khoá nhật ký đã bọc | `status` (`active`/`retired`/`erased`), `pin_wrap`, `recovery_wrap` (BLOB), `kdf` (TEXT JSON: tham số Argon2id, salt) |
| `diary_entry` | diary | Trang nhật ký của **một máy** cho một ngày | `date`, `device_id` (máy viết), `key_id`, `nonce`, `ciphertext` (BLOB), `seen` (JSON: các phiên bản máy viết đã đọc) |
| `note` | notes | Ghi chú Markdown (0006) | `title` (≤200, có thể rỗng), `body` (≤500 000), `seen` (JSON: máy → stamp mới nhất bản này đã thấy), `color` (0009, NULL = mặc định). Chữ là một đơn vị gộp, màu là đơn vị riêng ([notes.md](features/notes.md)) |
| `note_image` | notes | Ảnh trong ghi chú (0007) | `id` = 32 ký tự hex đầu của SHA-256 file ảnh, `data` (base64, file ≤ 2 MiB), `unused_since` (cục bộ, không đồng bộ). Không có tombstone ([notes.md](features/notes.md)) |
| `ai_key` | settings | Khoá API AI đã niêm phong bằng PIN AI + bí mật máy (0002) | `provider`, `region`, `model`, `key_hint` (4 ký tự cuối), `wrap` (BLOB), `kdf` (TEXT JSON) |

Chỉ mục: mỗi bảng có chỉ mục `local_seq`; thêm `goal(parent_id, position)`,
`task(quadrant, position)`, `task(completed_at)`, `task(due_at)`,
`penalty_event(state, created_at)`, `daily_completion(small_task_id, date)`, `focus_session(date)`,
`event(timetable_id, weekday, start_min)`, `event(roadmap_item_id)`, `diary_entry(date)`.

### Khoá trong bảng `setting`

Đọc/ghi qua [`get_raw_setting` / `set_raw_setting`](../../crates/core/src/settings/mod.rs).

| Khoá | Giá trị |
|---|---|
| `owner_name` | chữ hoặc null |
| `default_reward_pomodoro`, `default_penalty_overdue`, `default_penalty_pomodoro` | chữ hoặc null |
| `night_enabled` | bool, mặc định `false` |
| `prep_minutes`, `work_minutes`, `rest_minutes` | số, mặc định 10 / 25 / 5 |
| `timer_mode` | `"continuous"` / `"stepwise"` |
| `first_launch_done` | bool |
| `remind_events`, `remind_deadlines` | bool, mặc định `true` ([reminders.md](features/reminders.md)) |
| `remind_events_minutes` | số, mặc định 15 |
| `active_timetable_id` | id TKB đang dùng |
| `theme_laptop`, `theme_phone` | JSON giao diện, `null` = mặc định ([theme.md](features/theme.md)) |
| `theme_image:<mã băm>` | Ảnh của giao diện: tên, kích thước, dữ liệu base64 |

## Bảng chỉ ở máy (không sync, không backup)

| Bảng | Mục đích | Cột |
|---|---|---|
| `app_meta` | Khoá–giá trị của máy | `key`, `value` (xem bảng dưới) |
| `timer_state` | Trạng thái đồng hồ, đúng 1 hàng `id = 1` | `run_id`, `status` (`idle`/`running`/`paused`/`waiting`), `phase` (`prep`/`work`/`rest`; `prep` = đang chọn đồng hồ Chuẩn bị, còn lại là Làm + Nghỉ), `cycle` (1–4), `mode`, `phase_total_ms`, `phase_ends_at`, `remaining_ms`, `day` (ngày của thao tác gần nhất, 0004) |
| `tick_undo` | Ngăn xếp hoàn tác tích việc nhỏ trong ngày; xoá các ngày cũ khi đóng ngày | `seq` (tự tăng), `small_task_id`, `date`, `was_done` |
| `pin_attempt` | Đếm sai PIN / mã khôi phục nhật ký | `kind` (`pin`/`recovery`), `failures`, `last_failure_at` |
| `paired_device` | Danh sách máy tin cậy | `device_id`, `name`, `type` (`phone`/`computer`), `fingerprint` (SHA-256 chứng chỉ TLS, duy nhất), `paired_at`, `last_synced_at`, `received_seq` (mốc đã nhận từ máy kia), `acked_seq` (mốc máy kia xác nhận đã nhận), `revoked_at` |
| `ai_attempt` | Đếm sai PIN AI, 1 hàng `id = 1` (0002) | `failures`, `last_failure_at` |
| `ai_undo` | Bản chụp trước mỗi thay đổi TKB của app AI qua MCP, xoá khi hoàn lại hoặc sau 5 ngày (0003, [mcp.md](features/mcp.md) BR-MCP-07) | `id`, `created_at`, `client` (tên app AI), `action` (tên tool), `timetable_id`, `timetable_name`, `snapshot` (JSON: lịch, buổi, đầu việc, lịch đang dùng) |
| `theme_version` | 10 giao diện gần nhất mỗi loại máy (0005, [theme.md](features/theme.md)) | `id`, `device` (`laptop`/`phone`), `created_at`, `name`, `theme` (JSON) |
| `note_file` | File `.md` của từng ghi chú trong thư mục lưu (0008, [notes.md](features/notes.md)) | `note_id`, `file_name`, `file_hash`, `body_hash`, `version` (lúc khớp lần cuối) |
| `_sqlx_migrations` | Do `sqlx` quản lý | phiên bản migration đã chạy |

`paired_device` là bảng duy nhất có `DELETE` thật (khi ghép lại cùng máy, xoá hàng cũ trùng
`fingerprint` hoặc `device_id`).

### Khoá trong `app_meta`

| Khoá | Ghi bởi | Nghĩa |
|---|---|---|
| `device_id` | `db.rs` lần mở đầu | UUIDv7 của máy |
| `device_name` | `db.rs`, `device.rename` | Tên máy hiện cho máy khác |
| `last_closed_date` | `db.rs`, pomodoro | Ngày cuối đã đóng sổ; lần đầu = hôm qua |
| `change_counter` | `next_local_seq` | Bộ đếm tăng mỗi lần ghi, thành `local_seq` |
| `hlc_wall` | `make_stamp`, `observe_stamp_wall` | Phần wall lớn nhất đã thấy |
| `sync_port` | `sync/engine.rs` | Cổng TCP lần trước, để giữ cổng ổn định |
| `sync_log` | `sync/log.rs` | Nhật ký đồng bộ (JSON, tối đa 100 mục) |
| `ai_agent` | `ai.chooseAgent` | AI cài sẵn đã chọn (mỗi máy khác nhau nên không sync) |
| `auto_update`, `auto_update_checked_at`, `auto_update_last` | `update.rs`, `update/windows.rs` | Công tắc tự cập nhật; lần kiểm tra cuối và kết quả cuối (chỉ Android) |
| `background_sync` | `phone.rs` (Android) | Công tắc đồng bộ nền `on`/`off` |
| `reminders_checked_at` | `reminders_due` (Windows) | Đã nhắc tới lúc nào (ms) |
| `run_in_background`, `background_notice_shown`, `last_run_version` | `background.rs` (Windows) | Công tắc chạy ngầm `on`/`off` (chưa có = bật); đã báo "vẫn chạy ở khay"; phiên bản lần chạy trước |
| `note_windows` | `note_windows.rs` (Windows) | JSON các ghi chú đang nổi: `[{id, on_top, place: {x, y, width, height}}]`, tính bằng pixel thật |
| `note_folder` | `notes/folder.rs` (Windows) | Đường dẫn thư mục lưu ghi chú; rỗng hoặc chưa có = tắt |
| `mcp_link:<app>` | tự kết nối (Windows) | `1` = đã từng kết nối, không báo lại |

## Cái gì đi đâu

| Nhóm | Sync sang máy đã ghép | Vào file sao lưu | Ghi chú |
|---|---|---|---|
| 14 bảng đồng bộ (trừ `ai_key`) | Có | Có | Backup là toàn bộ hàng, kể cả bia mộ |
| `diary_key.pin_wrap` | Có | **Không** (đặt NULL khi xuất) | Khôi phục trên máy mới cần mã khôi phục |
| `ai_key` | Có | **Không** | Sau khi khôi phục phải nhập lại khoá API |
| Bảng chỉ ở máy | Không | Không | |
| Bí mật trong kho khoá OS | Bí mật nhật ký và AI gửi qua kênh TLS (`Message::Secrets`) | Không | Xem dưới |

Khôi phục backup là **gộp** (merge) bằng cùng cơ chế với sync, không thay thế dữ liệu hiện có.

## Bí mật trong kho khoá của OS

Không nằm trong DB, log hay backup. Windows: Credential Manager, service `app.selfmanager.desktop`.
Android: `android-native-keyring-store` (file riêng của app, mã hoá bằng khoá Android Keystore),
service `app.selfmanager.android`. Bản debug với `SELF_MANAGER_TEST_DIR` dùng service
`<service>.test.<dir>`.

| Tên mục | Nội dung |
|---|---|
| `tls_key` | Chứng chỉ tự ký + khoá riêng TLS của máy (dùng cho ghép máy và sync) |
| `diary_secret:<key_id>` | 32 byte bí mật máy, cùng PIN mở `pin_wrap` |
| `diary_pending:<key_id>` | Bí mật tạm khi khôi phục backup cần chuyển khoá nhật ký |
| `ai_secret:<ai_key_id>` | Bí mật máy dùng niêm phong khoá API AI |

## Quy ước thời gian, ngày, vị trí

- Thời điểm: `INTEGER` mili giây UTC (Unix epoch). Chỉ `Clock` đọc giờ.
- Ngày: `TEXT` `YYYY-MM-DD` theo múi giờ hiện tại của máy (`Clock::today_str`).
- Thứ: `weekday` 1 = Thứ 2 … 7 = Chủ nhật.
- Giờ trong TKB: `start_min`/`end_min` là phút từ 00:00; `end_min` > 1440 nghĩa là xong vào ngày hôm
  sau. Bản ≤ 0.6.6 còn lưu `start_min` ≥ 1440 cho giờ trước 07:00 (BR-TKB-01). Xem `event_end_min` trong
  [`util.rs`](../../crates/core/src/util.rs).
- `position`: chuỗi chỉ mục phân số (fractional index) cơ số 36, bắt đầu `m00000`; chèn giữa bằng
  `position_between`.
- Chữ: cắt khoảng trắng, chuẩn hoá Unicode NFC; chữ tuỳ chọn rỗng thành NULL (`clean_*_text`).

## Quy ước ID

- Mặc định UUIDv7 (`RandomSource::new_uuid_v7`).
- ID cố định để hai máy không tạo trùng:

| Bảng | Dạng id |
|---|---|
| `setting` | tên khoá, ví dụ `work_minutes` |
| `penalty_event` | `task_default:<task_id>`, `task_own:<task_id>`, `pomodoro_default:<YYYY-MM-DD>`, `small_task_own:<small_task_id>:<penalty_rev>` |
| `daily_completion` | `<small_task_id>:<YYYY-MM-DD>` |
| `focus_session` | `<run_id>:<cycle>` |
| `diary_entry` | `<YYYY-MM-DD>:<device_id>` |

## Migration

Trong [`db.rs`](../../crates/core/src/db.rs):

1. `MIGRATOR = sqlx::migrate!("../../migrations")`: file `.sql` được nhúng vào binary lúc build.
2. Trước đó app gọi [`copies::save_before_upgrade`](../../crates/core/src/copies.rs): sắp có migration mới thì lưu một bản sao;
   lưu không được thì dừng. Xem [data-copies.md](features/data-copies.md). `open_db` tạo thư mục nếu chưa có.
3. Mở pool (WAL, `synchronous = FULL`, foreign key bật, tối đa 4 kết nối), chạy `MIGRATOR.run`
   (lỗi → `IO` `migration_failed`). Trước đó, checksum đã ghi mà chỉ khác kiểu xuống dòng (LF/CRLF)
   được đổi theo bản build này; nội dung khác thật thì vẫn bị từ chối.
4. Khởi tạo nếu thiếu: `app_meta` (`device_id`, `device_name`, `last_closed_date` = hôm qua,
   `change_counter` = 0), hàng `timer_state` `idle`, hai hàng `pin_attempt`.

Migration chỉ tiến (forward-only), đánh số `NNNN_<tên>.sql`. Thêm bảng đồng bộ mới thì phải: có đủ
7 cột chung, thêm vào `TABLES` trong `merge.rs` (đúng thứ tự cha trước con), và cân nhắc có loại khỏi
backup không. Test bộ nhớ dùng `open_in_memory` (1 kết nối, cùng migration).

## Ghi chú lệch spec gốc

- Cột `updated_by` thay cho `updated_by_device`; `versions` + `local_seq` là chi tiết cài đặt thêm.
- `penalty_event` có `task_id` + `small_task_id` + `due_at` + `for_date` thay cho `source_id` +
  `triggered_for`. Id `small_task_own` có thêm `:<penalty_rev>`.
- `small_task` không có `done_at` / `archived_on`; thay bằng `daily_completion` cho mọi lần tích,
  `created_on` / `deleted_on` và `penalty_rev`.
- `timer_state` dùng `status` (`idle`/`running`/`paused`/`waiting`) + `phase` (`prep`/`work`/`rest`)
  thay cho `phase` có `idle` + `running` bool; thêm `run_id`, `phase_total_ms`.
- `paired_device` lưu `fingerprint` chứng chỉ thay cho `public_key`; thêm `paired_at`,
  `received_seq`, `acked_seq`.
- Bảng mới không có trong spec gốc: `ai_key` (sync, không backup), `ai_attempt` (máy).
- `app_meta` có thêm các khoá `hlc_wall`, `sync_port`, `ai_agent`, `auto_update*`, `background_sync`, `mcp_link:*`; bảng `ai_undo` (0003) và `theme_version` (0005) là thêm mới.
- Kho khoá OS có thêm `diary_pending:<id>` và `ai_secret:<id>`.
- Thư mục migration ở gốc repo (`migrations/`), không trong `crates/core`.
