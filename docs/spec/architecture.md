---
summary: Các lớp code, luồng gọi UI → command → CoreService → SQLite, lớp Platform, sự kiện, mô hình lỗi, vòng đời app và tác vụ nền.
code: [crates/app/src/lib.rs, crates/app/src/commands.rs, crates/app/src/platform.rs, crates/core/src/service.rs, crates/core/src/platform/mod.rs, crates/core/src/error.rs, ui/src/lib/api.ts, ui/src/Root.svelte]
related: [overview.md, data-model.md, commands.md, build-release-test.md]
---
# Kiến trúc

Một tiến trình (process) trên mỗi thiết bị. Không có server. UI là trang web Svelte chạy trong
WebView của Tauri; mọi dữ liệu và luật nghiệp vụ nằm trong core Rust, ghi vào một file SQLite.

## Sơ đồ tổng thể

```mermaid
flowchart LR
  subgraph Device["Một thiết bị: Windows hoặc Android"]
    UI["ui/: Svelte 5 (App.svelte hoặc mobile/)"] -->|"invoke qua lib/api.ts"| CMD["crates/app: commands.rs"]
    CMD --> SVC["crates/core: CoreService"]
    SVC --> MOD["Module nghiệp vụ: tasks, pomodoro, timetable..."]
    MOD --> DB[("SQLite: selfmanager.db")]
    SVC --> PLAT["Platform (trait)"]
    PLAT --> ADP["Adapter trong crates/app: keyring, mDNS, notification, pdfium, HTTPS"]
    ADP --> KT["Kotlin (chỉ Android): PhonePlugin, SelfUpdatePlugin, SyncService, MatrixWidget"]
    SVC -->|"EventSink: data_changed, ..."| UI
    SYNC["sync::SyncEngine"] --> SVC
    AIAPP["App AI: Claude Desktop, Claude Code, Cursor, Gemini CLI, Antigravity"] -->|"stdio, MCP"| BR["self-manager-mcp.exe (crates/mcp)"]
    BR -->|"named pipe + token (chỉ Windows)"| HOST["crates/app: mcp::host"]
    HOST --> SVC
  end
  SYNC <-->|"TLS 1.3, cùng mạng LAN"| PEER["Máy đã ghép"]
```

## Các lớp

### `crates/core` — lõi, không phụ thuộc Tauri

- [`CoreService`](../../crates/core/src/service.rs): cửa vào duy nhất của mọi thao tác. Giữ `pool`
  (SQLite), `plat` (Platform), `write_lock`, trạng thái nhật ký đang mở (`diary`), bộ đếm thay đổi
  (`changes`) và `SyncEngine` (tạo lười). Các method của `CoreService` cho từng tính năng nằm rải ở
  từng module bằng `impl CoreService` (ví dụ `diary_*` trong `diary/mod.rs`, `pair_*` trong
  `sync/pairing.rs`, `backup_*` trong `backup/mod.rs`, `ai_*` trong `ai/mod.rs`,
  `timetable_import` trong `import/mod.rs`).
- Module nghiệp vụ, mỗi module một thư mục `src/<module>/mod.rs` (không tách service/repo):
  `tasks`, `penalties`, `pomodoro`, `timetable`, `import` (`cells.rs`, `layout.rs`, `sources.rs`),
  `ai` (`providers.rs`, `agents.rs`, `picture.rs`, `rows.rs`), `roadmap`, `goals`, `diary`
  (`keys.rs`, `pages.rs`), `sync` (`engine.rs`, `pairing.rs`, `merge.rs`, `tls.rs`, `wire.rs`),
  `backup`, `settings`, `reminders`, `platform`.
- Tiện ích chung: [`db.rs`](../../crates/core/src/db.rs) (mở DB, migration, `app_meta`, đồng hồ
  HLC), [`crypto.rs`](../../crates/core/src/crypto.rs) (Argon2id, XChaCha20-Poly1305),
  [`util.rs`](../../crates/core/src/util.rs) (làm sạch chữ, `position_between`, giờ phút),
  [`errlog.rs`](../../crates/core/src/errlog.rs) (nhật ký lỗi trên máy),
  [`error.rs`](../../crates/core/src/error.rs) (`AppError`).
- Kiểu dữ liệu trả cho UI có `#[derive(TS)] #[ts(export)]` (thư viện `ts-rs`); khi chạy
  `cargo test`, file `.ts` được sinh vào `crates/core/bindings/` (đang commit trong repo).

### `crates/app` — vỏ Tauri

| File | Vai trò |
|---|---|
| [`lib.rs`](../../crates/app/src/lib.rs) | `run()`: đăng ký plugin, `setup` (dựng `Platform`, mở `CoreService`), khay hệ thống, vòng lặp nền, xử lý đóng cửa sổ, `invoke_handler` |
| [`commands.rs`](../../crates/app/src/commands.rs) | Mọi `#[tauri::command]`, struct input (`deny_unknown_fields`), `dispatch_json`. Chỉ chuyển đổi và gọi `CoreService`, không chứa luật |
| [`platform.rs`](../../crates/app/src/platform.rs) | Adapter thật: `KeyringSecrets`, `NotifyAlarm` (chuông + thông báo), `OsFiles`, `MdnsDiscovery`, `TauriEventSink` |
| [`web.rs`](../../crates/app/src/web.rs) | `HttpsWeb`: gọi HTTPS tới host AI được phép, không theo redirect, timeout 120 s, trả lời tối đa 2 MB |
| [`reading.rs`](../../crates/app/src/reading.rs) | `PdfiumReader`: đọc PDF bằng `pdfium.dll` đi kèm (`resources/reading`), tối đa 20 trang |
| [`agents.rs`](../../crates/app/src/agents.rs) | `LocalAgents` (chỉ Windows): tìm và chạy chương trình AI đã cài sẵn (PATH, `~/.local/bin`, `%APPDATA%\npm`) trong thư mục tạm rỗng, không cửa sổ |
| [`phone.rs`](../../crates/app/src/phone.rs) | Ảnh chụp dữ liệu cho widget (`WidgetSnapshot`) và công tắc đồng bộ nền; phần `android` gọi `PhonePlugin` |
| [`background.rs`](../../crates/app/src/background.rs) | **Chỉ Windows.** Công tắc chạy ngầm: ẩn xuống khay khi đóng, mục tự mở trong registry, `--hidden`. Xem [reminders.md](features/reminders.md) |
| [`note_desktop.rs`](../../crates/app/src/note_desktop.rs) | **Chỉ Windows.** Ghi chú nổi không có ô ở taskbar và Alt+Tab, vẫn thấy khi bấm Win+D. Xem [notes.md](features/notes.md) (BR-NOTE-31) |
| [`copies.rs`](../../crates/app/src/copies.rs) | Chỗ lưu và lịch lưu bản sao dữ liệu, khôi phục rồi mở lại app; luật nằm ở `crates/core/src/copies.rs`. Xem [data-copies.md](features/data-copies.md) |
| [`update.rs`](../../crates/app/src/update.rs) | Tự cập nhật từ GitHub Releases; phần `android` gọi `SelfUpdatePlugin`, [`update/windows.rs`](../../crates/app/src/update/windows.rs) dùng `tauri-plugin-updater` |
| [`backup_files.rs`](../../crates/app/src/backup_files.rs) | Lưu bản dự phòng vào Downloads, đọc file người dùng chọn (kể cả `content://`) |
| [`note_windows.rs`](../../crates/app/src/note_windows.rs) | **Chỉ Windows.** Cửa sổ ghi chú nổi (nhãn `note-<id>`, quyền ở `capabilities/note-window.json`): mở, ghim, nhớ chỗ, mở lại cùng app |
| [`note_folder.rs`](../../crates/app/src/note_folder.rs) | **Chỉ Windows.** Luồng riêng nhìn thư mục lưu mỗi 2 giây và sau mỗi lần ghi chú đổi, đưa file vào Thùng rác; luật nằm ở `crates/core/src/notes/folder.rs` |
| [`note_widgets.rs`](../../crates/app/src/note_widgets.rs) | Đổi ghi chú thành dữ liệu cho widget Android: danh sách, từng dòng không có ký hiệu Markdown |
| [`note_images.rs`](../../crates/app/src/note_images.rs) | Lưu, copy ảnh trong ghi chú và đọc ảnh từ clipboard Android |
| [`errors.rs`](../../crates/app/src/errors.rs) | Panic hook ghi nhật ký lỗi, dựng và ghi báo cáo lỗi (kể cả URI `content://` trên Android) |
| [`mcp/`](../../crates/app/src/mcp/) | **Chỉ Windows.** `mod.rs` (JSON-RPC của MCP, gọi tool), `tools.rs` (danh sách tool cố định → `CoreService`), `host.rs` (named pipe, token, giới hạn), `window.rs` (toast, hộp thoại "nhờ"), `connect.rs` (ghi cấu hình app AI), `autoconnect.rs` (tự quét và kết nối). Xem [mcp.md](features/mcp.md) |

### `crates/mcp` — cầu nối cho app AI (chỉ Windows)

Thư viện `self_manager_mcp` và chương trình `self-manager-mcp.exe` mà app AI chạy: [`wire.rs`](../../crates/mcp/src/wire.rs)
(lời chào, giới hạn dòng, `WIRE_VERSION`), [`endpoint.rs`](../../crates/mcp/src/endpoint.rs) (`mcp-endpoint.json`),
[`security.rs`](../../crates/mcp/src/security.rs) (DACL chỉ người dùng hiện tại), [`client.rs`](../../crates/mcp/src/client.rs)
(mở pipe), [`bridge.rs`](../../crates/mcp/src/bridge.rs) (chuyển stdio ↔ pipe, trả lời thay khi app chưa mở).
Không phụ thuộc `crates/core` hay Tauri.

### `ui/` — giao diện

- [`main.ts`](../../ui/src/main.ts) nạp font Be Vietnam Pro, `base.css`, gắn bắt lỗi toàn cục
  (`error`, `unhandledrejection` → `recordUiError`), mount `Root`.
- [`Root.svelte`](../../ui/src/Root.svelte) hỏi `app.state` (thử lại tối đa 20 lần, mỗi lần 100 ms,
  vì Android release có thể gọi trước khi core sẵn sàng) rồi chọn vỏ bằng
  [`chooseShell`](../../ui/src/lib/shell.ts): `platform = "android"` → `mobile/MobileApp.svelte`,
  còn lại → `App.svelte` (desktop, 8 trang trong `pages/`); địa chỉ có `?note=<id>` → `NoteWindow.svelte` (cửa sổ ghi chú nổi). Bản dev có thể ép vỏ mobile bằng
  `localStorage["sm-mobile"] = "1"`.
- [`lib/api.ts`](../../ui/src/lib/api.ts) là file duy nhất gọi `invoke`. Xem [commands.md](commands.md).
- [`lib/types.ts`](../../ui/src/lib/types.ts) là kiểu TypeScript **viết tay**, không import từ
  `crates/core/bindings/`. Đổi struct Rust phải sửa tay file này.

### Kotlin (chỉ Android)

Nằm trong `crates/app/gen/android/app/src/main/java/app/selfmanager/android/`:

| File | Vai trò |
|---|---|
| `MainActivity.kt` | `TauriActivity`, bật edge-to-edge; `SystemBars` đặt màu biểu tượng thanh hệ thống theo giao diện |
| `PhonePlugin.kt` | Plugin `phone`: `showWidget` (lưu snapshot JSON cho widget), `systemBars` (nền trang tối hay sáng), `backgroundSync` (bật/tắt `SyncService`), `scheduleReminders`, `showNotes` / `pinnedNotes` / `pinNote` / `noteTarget` / `showKeyboard` (widget ghi chú) |
| `Reminders.kt` | Giữ danh sách nhắc do core tính, hẹn bằng `AlarmManager`, hiện thông báo khi tới mốc và hẹn lại sau khi khởi động lại máy |
| `SyncService.kt` | Foreground service giữ wake lock và Wi-Fi lock để vòng sync Rust sống khi tắt màn hình; không tự làm việc gì, `START_NOT_STICKY` |
| `MatrixWidget.kt` | Hai widget màn hình chính (`MatrixWidgetLarge`, `MatrixWidgetSmall`) vẽ từ snapshot trong SharedPreferences |
| `NoteWidgets.kt` | Widget ghi chú: `NoteListWidget`, `NoteWidget`, dòng cuộn được gửi kèm widget (Android 12+) hoặc qua `NoteRowsService` (cũ hơn); `NoteTarget` giữ ghi chú mà widget muốn mở |
| `SelfUpdatePlugin.kt` | Plugin `self-update`: `canInstall`, `requestInstallPermission`, `unmetered`, `install` |

## Luồng một lệnh

1. Trang gọi `api.taskMove(...)` → `call('task.move', input)` trong `api.ts`.
2. `call` đổi dấu chấm thành gạch dưới (`task_move`) và gọi `invoke('task_move', { input })`.
3. Tauri tìm hàm trong `invoke_handler`; `Checked<MoveTask>` từ chối ngay input không đọc được.
4. Command gọi `dispatch_json` với tên `task.move`, rồi tới `svc.task_move(...)` (`AppCoreState` được `app.manage` lúc setup).
5. `CoreService` khoá `write_lock`, mở transaction, gọi hàm module (`tasks::move_task`), commit,
   rồi phát sự kiện (`emit_penalties`, `emit_data_changed`).
6. Kết quả trả về dạng JSON; lỗi trả về dạng `AppError` (xem dưới).

Hai kiểu command:

- **Command điều phối** (macro `dispatched!`): hầu hết các lệnh. Tên hàm `area_verb` gọi
  [`dispatch_json`](../../crates/app/src/commands.rs) với tên `area.verb`. Test hợp đồng và các công cụ MCP
  trùng việc với một lệnh cũng đi qua cùng chỗ này.
- **Command trực tiếp**: các lệnh cần `AppHandle` hoặc cửa sổ (cập nhật, chạy nền, ghi chú nổi, chọn chỗ lưu file, MCP);
  có struct input riêng.

## Lớp Platform

[`Platform`](../../crates/core/src/platform/mod.rs) gom mọi thứ phụ thuộc hệ điều hành thành trait,
để core test được bằng bản giả (`Fake*`). `Platform::fake_windows()` dựng bộ giả cho test.

| Trường | Trait | Bản thật (Windows / Android) | Bản giả / rỗng |
|---|---|---|---|
| `clock` | `Clock` | `SystemClock` | `FakeClock` (mặc định 16/12/2026 13:00, UTC+7) |
| `random` | `RandomSource` | `OsRandom` (UUIDv7) | `FakeRandom` |
| `alarm` | `Alarm` | `NotifyAlarm`: Windows phát chuông WAV tự sinh + thông báo; Android hẹn thông báo chính xác cho từng lúc hết pha. `notify` hiện thông báo không chuông, `schedule_reminders` giao danh sách nhắc cho Android | `FakeAlarm` |
| `secrets` | `Secrets` | `KeyringSecrets`: Windows Credential Manager / Android Keystore | `FakeSecrets` |
| `web` | `Web` | `HttpsWeb` | `NoWeb`, `FakeWeb` |
| `agents` | `Agents` | Windows `LocalAgents`; Android `NoAgents` | `FakeAgents` |
| `pdf` | `Pdf` | `PdfiumReader` | `UnavailablePdf` |
| `files` | `Files` | `OsFiles`: mở link http/https; mở Cài đặt Windows (`notifications`, `camera`, `battery`); Android từ chối mở cài đặt | `FakeFiles` |
| `discovery` | `Discovery` | `MdnsDiscovery` (`_selfmanager._tcp.local.`, chỉ quảng bá id + port, chỉ IPv4 riêng) | `NoopDiscovery` |
| `qr` | `Qr` | `LocalQr` (SVG, mức sửa lỗi L) | — |
| `events` | `EventSink` | `TauriEventSink` (`app.emit`) | `RecordingEventSink` |
| `platform_name` | `&str` | `"windows"` / `"android"` | `"windows"` |

Tên thiết bị mặc định: Windows lấy biến `COMPUTERNAME`, Android là `"Điện thoại Android"`.

## Sự kiện gửi lên UI

Core phát qua `plat.events.emit(name, payload)`; UI nghe bằng `api.onEvent`. Danh sách đầy đủ ở
[commands.md](commands.md#sự-kiện-gửi-lên-ui). Quy ước chính:

- Mọi lệnh ghi xong đều gọi `emit_data_changed(areas)`: tăng bộ đếm `changes` (đánh thức sync) và
  phát `data_changed { areas }`. Các trang chỉ cần nghe `data_changed` để tải lại.
- Lệnh chỉ đọc (`*_list`, `*_get`, `timetable_week`...) không phát gì, trừ khi việc đọc kích hoạt
  luật (ví dụ `task_list` có thể tạo phạt → `penalty_created`).

## Mô hình lỗi

- Mọi lỗi nghiệp vụ là [`AppError`](../../crates/core/src/error.rs) `{ code, message, details }`.
  `code` là một trong `VALIDATION`, `NOT_FOUND`, `CONFLICT`, `LOCKED`, `AUTH_FAILED`,
  `RATE_LIMITED`, `UNSUPPORTED`, `IO`, `NETWORK`, `VERSION`. `message` là câu tiếng Việt hiện
  thẳng cho người dùng. `details.reason` là khoá tiếng Anh ổn định (ví dụ `diary_locked`,
  `rate_limited`); `details` còn có thể có `field`, `conflict_ids`, `retry_after_s`, `count`.
- Lỗi `sqlx` tự đổi thành `IO` "Không thể truy cập dữ liệu cục bộ", reason `sqlx_<loại>`.
- Command điều phối lỗi giải mã input → `VALIDATION`, reason `invalid_input`, `field` là trường
  mặc định của lệnh. Tên lệnh lạ → `UNSUPPORTED`, reason `unknown_command`.
- Command trực tiếp lỗi giải mã input do chính Tauri từ chối, trả **chuỗi** chứ không phải
  `AppError`; `errorMessage` trong `api.ts` vẫn hiện được chuỗi đó.
- Phía UI: `call` bắt lỗi, ghi vào nhật ký lỗi (`errors_record`, chỉ tên lệnh dạng snake_case,
  `code`, `reason`) rồi ném tiếp. Trang hiện `errorMessage(err)` bằng toast (`showToast`) hoặc
  ngay trong form.
- Nhật ký lỗi trên máy: `errors.jsonl` trong thư mục dữ liệu, quá 512 KB thì đổi thành
  `errors.old.jsonl`. Chỉ giữ token máy (tên lệnh, mã lỗi, reason, vị trí code), không giữ câu
  chữ người dùng. Panic được ghi qua `install_panic_hook` (chỉ tên file và dòng). Chi tiết ở
  `features/update-errlog.md`.

## Vòng đời app

**Khởi động** (`setup` trong [`lib.rs`](../../crates/app/src/lib.rs)):

1. Chọn kho bí mật (`init_secret_store`, Android cần chọn trước).
2. Thư mục dữ liệu = `app_data_dir()` (Windows: `%APPDATA%\app.selfmanager.desktop\`). Bản debug
   có biến `SELF_MANAGER_TEST_DIR` thì dùng thư mục đó; kho khoá khi ấy dùng service
   `<identifier>.test.<dir>` để không đụng khoá thật. Bản release bỏ qua biến này.
3. Tạo `ErrorLog`, cài panic hook, dựng `Platform`.
4. `CoreService::open`: mở `selfmanager.db` (sao lưu trước, chạy migration, khởi tạo `app_meta`,
   `timer_state`, `pin_attempt`), rồi chạy `run_scheduler` một lần. Windows: mở pipe MCP và tự kết nối app AI
   ([mcp.md](features/mcp.md)).
5. Android: xin quyền thông báo nếu chưa hỏi, sau đó bật lại đồng bộ nền nếu đã bật
   (`phone::android::on_start`), rồi kiểm tra cập nhật (`update::android::on_start`); bắt đầu
   theo dõi để vẽ lại widget (`watch_widget`) và hẹn lại nhắc nhở (`watch_reminders`).
   Windows: cửa sổ được tạo ẩn rồi mới hiện; Windows tự mở app (`--hidden`) thì hiện phóng to
   ([reminders.md](features/reminders.md), BR-REM-09).
6. Khởi động sync (`sync_start`): chỉ tạo `SyncEngine` khi có ít nhất một máy đã ghép chưa thu hồi.
7. Windows: tạo biểu tượng khay với menu "Mở Self Manager" và "Thoát".
8. Bắt đầu vòng lặp nền 1 giây.

**Một bản duy nhất (Windows)**: plugin `single-instance` — mở lần hai thì hiện và focus cửa sổ cũ.
Khi có `SELF_MANAGER_TEST_DIR` (bản debug) thì tắt, để chạy hai bản song song làm hai thiết bị.

**Đóng cửa sổ**: nếu công tắc chạy ngầm đang bật (mặc định, [reminders.md](features/reminders.md)) hoặc đồng hồ
Pomodoro đang chạy thì chặn đóng và ẩn cửa sổ (app vẫn chạy, còn khay); nếu không thì đóng bình thường. Khi app thoát (`RunEvent::Exit`) gọi `sync_stop` và (Windows)
xoá `mcp-endpoint.json`.

**Khoá nhật ký khi rời app**: vòng lặp nền đo thời gian app "không ở phía trước" — Windows là
không cửa sổ nào của app nằm trước mặt (`in_front`, theo `GetForegroundWindow`), Android là sau `WindowEvent::Suspended` đến `Resumed`. Đủ 60 giây
(`DIARY_BACKGROUND_LIMIT`) thì gọi `diary_lock("background")`, phát `diary_locked`.

## Luồng nền và đồng thời

- Runtime: tokio của Tauri (`tauri::async_runtime`). Command đều là `async`.
- **Một hàng ghi**: hầu hết method của `CoreService` (cả đọc) khoá `write_lock` (tokio `Mutex`)
  suốt transaction, nên trong một thiết bị không có ghi chồng nhau. Khoá `diary` luôn lấy sau
  `write_lock`. Pool SQLite tối đa 4 kết nối, WAL, `synchronous = FULL`, bật foreign key.
- **Vòng lặp nền 1 giây** (`lib.rs`): kiểm tra khoá nhật ký; nếu đồng hồ đang chạy và
  `remaining_ms == 0` thì chạy `run_scheduler` ngay; cứ 60 giây chạy `run_scheduler` một lần. Windows: sang phút mới thì gọi `reminders_due` và hiện từng thông báo nhắc.
- [`run_scheduler`](../../crates/core/src/service.rs) theo thứ tự: đối chiếu đồng hồ
  (`pomodoro::reconcile_timer`) → luật việc (`tasks::evaluate_rules`) → đóng các ngày đã qua
  (`pomodoro::close_missed_days`). Sau đó phát `data_changed`, `timer_phase_ended`, `day_changed`,
  `penalty_created` nếu có. Cũng chạy lúc mở app và sau mỗi lần gộp dữ liệu sync
  (`after_merge`, kèm huỷ phạt oan `void_unearned_penalties`).
- **Sync**: `SyncEngine` có `accept_loop` (nghe TLS) và `dial_loop` (gọi máy khác mỗi 5 s), ping
  5 s, coi mất kết nối sau 20 s im lặng (45 s với bản cũ); mDNS chạy trên một thread riêng. Chi tiết ở
  `features/sync-pairing.md`.
- **Android**: `watch_widget` gộp các sự kiện `data_changed`, `day_changed`, `timer_phase_ended`,
  đợi 500 ms rồi đẩy snapshot mới sang widget. `watch_reminders` làm tương tự với danh sách nhắc.
- **Đóng cửa sổ** dùng `block_on` để hỏi trạng thái đồng hồ (đồng bộ, trên thread UI).

## Ghi chú lệch spec gốc

- Module core là một file `mod.rs` (hoặc vài file con), không chia `service.rs` + `repo.rs` như
  `webNOcode_for_SM/WebNOcode_DesignSystem.md` §1.
- Không có thư mục `plugins/platform-android/`; Kotlin nằm trong project Android sinh ra
  `crates/app/gen/android` (được commit). Không có plugin Kotlin cho mDNS, chặn chụp màn hình:
  mDNS làm bằng Rust (`mdns-sd`). Chuông Pomodoro trên Android dùng thông báo hẹn giờ của
  `tauri-plugin-notification`; nhắc nhở dùng `AlarmManager` qua `Reminders.kt`.
- Bộ trait Platform khác spec: không có `Ocr` (đọc ảnh chuyển sang AI); thêm `Web`, `Agents`,
  `Pdf`, `EventSink`.
- Scheduler không đợi sync tối đa 10 s lúc mở app; phạt oan được huỷ sau khi gộp. Scheduler chạy
  mỗi 60 s và khi pha đồng hồ hết, không có mốc riêng lúc 00:00 hay "on resume".
- "Một hàng ghi" làm bằng `Mutex` quanh transaction chứ không phải hàng đợi ghi riêng.
- Khoá nhật ký tính từ lúc app không còn ở trước mặt (Windows), không chỉ khi app chạy nền.
- Đóng cửa sổ thì ẩn xuống khay cả khi đồng hồ không chạy (spec gốc: thoát), để nhắc nhở được; tắt công tắc
  chạy ngầm thì về đúng ý spec gốc.
- Kiểu TypeScript ở UI viết tay, không dùng file `ts-rs` sinh ra.
- Sync Android có thể chạy nền qua `SyncService` (công tắc), spec gốc nói "chỉ khi ở foreground".
