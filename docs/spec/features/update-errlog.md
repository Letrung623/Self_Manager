---
summary: Tự cập nhật từ GitHub Releases — Windows tải sẵn rồi hỏi (kiểm chữ ký), Android tự cài trên Wi-Fi (kiểm SHA-256) — bản sao dữ liệu hằng ngày trên Windows, và nhật ký lỗi trên máy chỉ chứa mã máy, xuất ra file báo cáo khi người dùng muốn.
code: [crates/app/src/update.rs, crates/app/src/update/windows.rs, crates/app/windows/hooks.nsh, crates/core/src/db.rs, ui/src/components/UpdateNotice.svelte, scripts/release-windows.ps1, crates/app/gen/android/app/src/main/java/app/selfmanager/android/SelfUpdatePlugin.kt, ui/src/components/UpdateSettings.svelte, crates/core/src/errlog.rs, crates/app/src/errors.rs, crates/app/src/commands.rs, ui/src/lib/api.ts, ui/src/main.ts, ui/src/pages/SettingsPage.svelte, scripts/release-android.ps1]
tables: [app_meta]
related: [mobile-android.md, settings.md, ../build-release-test.md, ../architecture.md]
---
# Tự cập nhật & báo cáo lỗi

## Mục đích

- **Tự cập nhật**: điện thoại cài APK ngoài cửa hàng vẫn tự lên bản mới, mà không tin bất kỳ nguồn
  nào ngoài trang phát hành GitHub của dự án.
- **Báo cáo lỗi**: khi app trục trặc, người dùng xuất được một file văn bản gửi cho người phát triển.
  File chỉ có mã kỹ thuật, không có nội dung của người dùng; app không tự gửi đi đâu.

## Hành vi

### Android

1. Cài đặt (điện thoại: Thêm → Cài đặt) → mục `[data-id=cd-cap-nhat]` "Cập nhật ứng dụng", chỉ hiện khi
   `update.status` trả `available: true` (Android). Công tắc `cd-cong-tac-cap-nhat` "Tự cập nhật phiên
   bản mới": "Mỗi ngày một lần, khi đang dùng Wi-Fi, app tìm bản mới trên trang phát hành của Self
   Manager rồi tự cài. Đang dùng bản <x.y.z>.". Mặc định tắt; lần đầu mở app không hỏi gì.
2. Bật → `update.set {enabled: true}` → Kotlin `canInstall`; chưa có quyền thì mở màn Android "Cài ứng
   dụng không rõ nguồn gốc" cho app (`requestInstallPermission`). Quay lại mà chưa cho phép → lưu `off`,
   UI hiện `[data-id=cd-cap-nhat-loi]` "Chưa được phép cài ứng dụng nên tự cập nhật vẫn tắt. Bật lại và
   chọn “Cho phép từ nguồn này”.". Cho phép → lưu `on`.
3. Việc kiểm tra chỉ chạy **lúc app khởi động** ([`on_start`](../../../crates/app/src/update.rs)), sau
   câu hỏi quyền thông báo và bật đồng bộ nền:
   1. Xoá mọi file `update-*.apk` cũ trong thư mục cache.
   2. Không `on` → dừng. `on` mà quyền cài đã bị thu hồi → đổi thành `off`, dừng.
   3. Chưa đủ 24 giờ kể từ lần kiểm trước (`auto_update_checked_at`) → dừng. Đồng hồ lùi về trước mốc
      đó thì coi như tới hạn.
   4. Mạng hiện tại không phải loại không tính cước (`NET_CAPABILITY_NOT_METERED`, thường là Wi-Fi) →
      dừng, không ghi gì.
   5. Tải manifest `https://github.com/Letrung623/Self_Manager/releases/latest/download/android-latest.json`
      (≤ 64 KiB), kiểm hợp lệ, ghi `auto_update_checked_at = now`.
   6. Phiên bản manifest không mới hơn bản đang chạy → kết quả `up to date (<bản>)`.
   7. Tải APK (≤ 200 MiB), so SHA-256 với manifest, lưu `cache/update-<version>.apk`, gọi Kotlin
      `install`.
   8. Ghi kết quả vào `auto_update_last`: `installing <version>`, `up to date (…)` hoặc `error: <lý do>`.
4. Kotlin [`SelfUpdatePlugin.install`](../../../crates/app/gen/android/app/src/main/java/app/selfmanager/android/SelfUpdatePlugin.kt)
   chỉ nhận file nằm trong cache của app, cài qua `PackageInstaller` session (`MODE_FULL_INSTALL`, đúng
   package). Từ Android 12 xin `USER_ACTION_NOT_REQUIRED`; nếu hệ thống vẫn cần người dùng xác nhận thì
   mở màn xác nhận của Android. Android tự từ chối APK không ký bằng khoá phát hành của app.

### Windows

Có từ bản 0.4.2, **mặc định bật**. Code: [`update/windows.rs`](../../../crates/app/src/update/windows.rs) trên `tauri-plugin-updater`.

1. Mỗi lần mở app, rồi mỗi 24 giờ khi app còn chạy (lỗi mạng thì thử lại sau 1 giờ), app hỏi
   `releases/latest/download/windows-latest.json`. Có bản mới thì tải ngầm bộ cài về
   `<cache app>/updates/update-<v>.exe`; file đã có và đúng chữ ký thì không tải lại.
2. Tải xong → event `update_ready` → vỏ desktop hiện dòng `[data-id=bao-ban-moi]` ở góc dưới phải: "Đã có bản
   **x.y.z**", "Cập nhật" `nut-cap-nhat`, "Để sau" `nut-de-sau`
   ([`UpdateNotice.svelte`](../../../ui/src/components/UpdateNotice.svelte)). Tự ẩn sau 15 giây; ngừng đếm khi chuột hoặc
   focus ở trên đó. Chưa hiện khi đồng hồ Pomodoro đang chạy hoặc hộp chào mừng đang mở. Đã ẩn thì lần mở app sau mới hiện lại.
3. "Cập nhật" → lưu và khoá nhật ký đang mở → `update.install`: đồng hồ đang chạy thì từ chối; làm mới bản sao hôm nay
   (BR-UPD-12); chạy bộ cài với `/P /UPDATE /R`; app thoát, bộ cài cài đè rồi mở bản mới.
4. Cài đặt → "Cập nhật ứng dụng": công tắc (tắt thì không tự kiểm và không báo), "Kiểm tra ngay" `cd-kiem-tra-ban-moi`,
   và "Cập nhật" `cd-cai-ban-moi` khi đã có bản tải sẵn.

### Ghi lỗi

Ba nguồn ghi vào nhật ký lỗi ([`ErrorLog`](../../../crates/core/src/errlog.rs)):

1. **`command`** — mọi lần gọi command từ UI bị lỗi ([`call`](../../../ui/src/lib/api.ts)): ghi tên
   command dạng snake_case (`smallTask.setDone` → `small_task.set_done`), `code` và `reason` của
   `AppError`. Ghi kiểu "bắn rồi quên": không chờ, lỗi khi ghi thì bỏ qua; lỗi gốc vẫn ném lên trang như
   cũ.
2. **`ui`** — lỗi JavaScript chưa bắt (`window` `error` và `unhandledrejection`,
   [`main.ts`](../../../ui/src/main.ts)): `reason` = tên lớp lỗi snake_case (`TypeError` →
   `type_error`), `location` = `file:dòng:cột` của script (chỉ tên file, bỏ URL/query). Rejection là
   `AppError` thì bỏ qua vì đã ghi ở (1).
3. **`panic`** — panic trong Rust ([`install_panic_hook`](../../../crates/app/src/errors.rs)): chỉ
   `location` = `<tên file>:<dòng>`; không đọc payload của panic. Hook cũ vẫn chạy tiếp.

### Xuất báo cáo

1. Cài đặt → "Báo lỗi" (`[data-id=cd-bao-loi]`): "Chỉ gồm phiên bản, hệ điều hành, giờ và mã lỗi ·
   không có nội dung của bạn · file nằm trên máy, app không gửi đi đâu".
2. "Xuất báo cáo lỗi" (`[data-id=cd-xuat-bao-cao-loi]`) → hộp lưu file của hệ thống, tên mặc định
   `SelfManager-bao-cao-loi-YYYY-MM-DD.txt`, bộ lọc "Văn bản" (`.txt`). Huỷ → không làm gì.
3. `errors.export {destination}` → dựng báo cáo, ghi đè file đã chọn (Android: URI `content://` qua
   plugin `fs`) → toast "Đã lưu báo cáo lỗi ra file". Lỗi → toast "Không lưu được báo cáo lỗi vào nơi
   đã chọn".

Định dạng báo cáo ([`render_report`](../../../crates/core/src/errlog.rs)):

```text
Self Manager - Báo cáo lỗi
Phiên bản: 0.3.0
Nền tảng: windows
Hệ điều hành: Windows 10.0.19045
Xuất lúc: 2026-12-22 13:53:20 +07:00
Số lỗi: 2

2026-12-22 13:53:00 +07:00 | command | command=task.update | code=NOT_FOUND | reason=task_not_found
2026-12-22 13:53:10 +07:00 | ui | reason=type_error | at=index-abc.js:10:20
```

Sự kiện xếp cũ trước, mới sau; giờ theo múi giờ máy lúc xuất. Không có lỗi → "Không có lỗi nào".
"Hệ điều hành": `Windows <major>.<minor>.<build>` (từ `RtlGetVersion`) hoặc `Android <release> (API
<sdk>)`.

### App AI nhờ xuất (MCP, chỉ Windows)

Tool `ask_user_to_save_error_report` mở Cài đặt, hỏi "🤖 <app AI> nhờ bạn …", đồng ý thì chạy "Xuất báo cáo lỗi" như trên.
App AI không nhận nội dung hay đường dẫn file. Xem [mcp.md](mcp.md) BR-MCP-06.

## Quy tắc

- **BR-UPD-01** Chỉ tải từ `https://` không cổng lạ, host thuộc `github.com`,
  `objects.githubusercontent.com`, `release-assets.githubusercontent.com`; kiểm cả từng bước redirect
  (tối đa 5). Bản debug được phép thêm `http://10.0.2.2` và `http://127.0.0.1` để thử; bản release thì
  không. Manifest có thể đổi URL qua biến build `SM_UPDATE_MANIFEST_URL` chỉ ở bản debug.
- **BR-UPD-02** Manifest `{version, apk_url, sha256}`: `version` đúng dạng `x.y.z` (cho phép `v` đầu),
  `apk_url` qua BR-UPD-01, `sha256` 64 ký tự hex. Sai → `error: …`, không tải APK.
- **BR-UPD-03** Chỉ cài khi bản manifest **lớn hơn hẳn** bản đang chạy (so ba số). Bản bằng, cũ hơn,
  hay có hậu tố (`0.3.0-beta`) không bao giờ được cài.
- **BR-UPD-04** APK phải khớp SHA-256 của manifest; tối đa 200 MiB (theo `Content-Length` và theo số
  byte thực nhận). Kết nối: TLS với gốc tin cậy `webpki-roots`, chờ nối 15 giây, cả lượt tối đa 600 giây.
- **BR-UPD-05** Kiểm tối đa một lần mỗi 24 giờ, chỉ lúc khởi động, chỉ trên mạng không tính cước, chỉ khi
  người dùng đã bật và app vẫn còn quyền cài.
- **BR-UPD-10 Chữ ký (Windows).** Chỉ cài bộ cài ký bằng khoá cập nhật của chủ dự án; khoá công khai nằm trong
  `tauri.conf.json`. `requireSignedVersion`: chữ ký phải mang đúng số phiên bản manifest đưa ra, nên không ai ép được máy
  về một bản cũ. Bản debug chỉ cập nhật từ `http://127.0.0.1`, không bao giờ từ GitHub.
- **BR-UPD-11 Nâng cấp không đụng dữ liệu.** Tự cập nhật chạy với `/UPDATE`, chế độ không gỡ bản cũ. Cài tay một bản khác
  phiên bản đang có: hook `KeepDataOnUpgrade` ([`hooks.nsh`](../../../crates/app/windows/hooks.nsh)) bật cùng chế độ đó, nên chọn
  gì ở trang "Already Installed" cũng là cài đè. Lý do: trình gỡ có ô "Delete the application data", từng làm mất dữ liệu
  thật ngày 24/12/2026. Gỡ app từ Windows Settings thì ô đó vẫn có hiệu lực.
- **BR-UPD-12 Bản sao hằng ngày (Windows).** Lúc mở app và mỗi giờ, [`daily_copy`](../../../crates/core/src/db.rs) ghi
  `%LOCALAPPDATA%\Self Manager Backups\selfmanager-<YYYY-MM-DD>.db` nếu hôm nay chưa có; giữ 7 bản mới nhất. Database chưa có
  dữ liệu thì không chép. Thư mục nằm ngoài thư mục dữ liệu nên gỡ app không xoá. File là SQLite không mã hoá như file gốc
  (nhật ký bên trong vẫn mã hoá).
- **BR-UPD-06 (gốc AC-61)** Nhật ký lỗi chỉ giữ token máy: `command` khớp `[a-z_.]{1,64}`, `reason` khớp
  `[a-z0-9_]{1,64}`, `location` = tên file (`[A-Za-z0-9_.-]{1,64}`) + 1–2 số (mỗi số 1–9 chữ số),
  `code` thuộc danh sách `ErrorCode`. Trường sai mẫu bị bỏ (kể cả khi đọc lại file và khi xuất báo cáo).
  Không bao giờ ghi message, tên việc, chữ nhật ký, PIN, khoá, đường dẫn đầy đủ, tên máy hay địa chỉ mạng.
- **BR-UPD-07** `errors.record` từ trang chỉ nhận `source` `command` hoặc `ui` (trang không giả được
  `panic`), và từ chối **cả bản ghi** nếu có trường lạ (ví dụ `message`).
- **BR-UPD-08** Lưu tại thư mục dữ liệu app (cạnh `selfmanager.db`): dòng JSON trong `errors.jsonl`.
  Khi thêm dòng sẽ vượt 512 KiB, file đổi tên thành `errors.old.jsonl` (ghi đè bản cũ hơn) và bắt đầu
  file mới — tối đa khoảng 1 MiB, không xoá theo thời gian. Ghi lỗi hỏng thì im lặng bỏ qua.
- **BR-UPD-09** Không gì rời máy ngoài file báo cáo người dùng tự lưu. Khi chạy test UI (transport
  giả) thì không ghi gì.

## Trạng thái & lỗi

| Khoá `app_meta` | Giá trị |
|---|---|
| `auto_update` | `on` / `off` (chưa có = tắt trên Android, bật trên Windows) |
| `auto_update_checked_at` | ms UTC lần tải manifest thành công gần nhất |
| `auto_update_last` | `installing <v>`, `up to date (<v>)`, `error: <lý do>` (ví dụ `HTTP 404`, `file too large`, `downloaded APK does not match its SHA-256`, `APK address is not on GitHub`) |

Hai khoá sau chỉ Android dùng. Windows: lỗi khi tự kiểm im lặng; khi bấm nút thì hiện toast — `IO` `update_check_failed`,
`update_save_failed`, `update_read_failed`, `update_install_failed`; `CONFLICT` `timer_running`, `no_update_ready`.

Lỗi tự cập nhật trên Android không hiện cho người dùng và **không** vào nhật ký lỗi; chỉ nằm ở `auto_update_last`.
Lỗi xuất báo cáo: `IO` `error_report_write_failed`.

## Dữ liệu

- `app_meta`: ba khoá ở trên (chỉ trên máy, không sync, không backup).
- File: `errors.jsonl`, `errors.old.jsonl` trong thư mục dữ liệu app; `update-<v>.apk` trong cache
  (xoá ở lần khởi động sau).
- Một dòng log: `{"at_ms":…, "source":"command|ui|panic", "command"?, "code"?, "reason"?, "location"?}`.

## Commands

| Command | Input | Output |
|---|---|---|
| `update.status` | – | `{available, enabled, version, can_check, ready_version}` |
| `update.set` | `{enabled}` | như trên |
| `update.check` | – | như trên; Windows kiểm và tải ngay |
| `update.install` | – | không trả về khi thành công (app thoát); Android `UNSUPPORTED` |
| `errors.record` | `{source, command?, code?, reason?, location?}` | `{}` (gọi thẳng `errors_record`, không qua `call`) |
| `errors.export` | `{destination}` | `{}` |

Lệnh plugin Kotlin `self-update`: `canInstall`, `requestInstallPermission`, `unmetered`, `install
{path}`.

## Giao diện

- [`UpdateSettings.svelte`](../../../ui/src/components/UpdateSettings.svelte): ẩn hoàn toàn khi
  `available: false` (bản debug Windows). Sau khi bật/tắt, công tắc luôn đặt lại theo `enabled` core trả.
- Mục "Báo lỗi" có trên cả desktop và điện thoại, trong [`SettingsPage.svelte`](../../../ui/src/pages/SettingsPage.svelte).

## Kiểm thử

- Rust: test trong [`update.rs`](../../../crates/app/src/update.rs) (`only_github_over_https`,
  `never_installs_an_older_or_equal_version`, `reads_a_manifest_and_rejects_bad_ones`,
  `hashes_like_sha256sum`, `checks_at_most_once_a_day`, `release_builds_ignore_the_emulator_host`);
  [`crates/core/tests/error_log.rs`](../../../crates/core/tests/error_log.rs) (lọc trường, file log
  không chứa chữ người dùng, báo cáo từ log bị sửa tay, xoay vòng file, định dạng báo cáo, log rỗng);
  [`crates/app/tests/error_log.rs`](../../../crates/app/tests/error_log.rs) (từ chối bản ghi có
  message, trang không ghi được panic, panic không lộ payload/tên máy).
- UI: [`ui/src/tests/errorLog.test.ts`](../../../ui/src/tests/errorLog.test.ts) ("Error log",
  "Settings error report"); "Self-update switch" trong
  [`ui/src/tests/mobile.test.ts`](../../../ui/src/tests/mobile.test.ts);
  [`updateNotice.test.ts`](../../../ui/src/tests/updateNotice.test.ts) (dòng báo bản mới, mục cài đặt Windows).
- Rust: [`daily_copy.rs`](../../../crates/core/tests/daily_copy.rs) (BR-UPD-12).
- App thật: tự cập nhật trên emulator — mục Gotchas của
  [verify phone-shell.md](../../../.claude/skills/verify-self-manager/features/phone-shell.md).
- Phát hành: [`scripts/release-android.ps1`](../../../scripts/release-android.ps1) dựng APK ký và
  `android-latest.json`; phải đánh dấu release là "latest" để link `releases/latest/download/…` trỏ đúng.

## Ghi chú

- Lỗi xảy ra hoàn toàn trong Rust mà không đi qua command (vòng đồng bộ, tự cập nhật, scheduler nền)
  không được ghi, trừ khi panic.
- Lần gọi `errors.export` thất bại cũng được ghi (nó đi qua `call`).
- Google Play Protect có thể chặn cài APK ngoài cửa hàng trước khi cập nhật (xem verify).
- Lệch spec gốc:
  - Spec gốc không có tự cập nhật và báo cáo lỗi; cả hai là phần thêm. Spec nói "no telemetry": vẫn
    đúng — không có gì tự gửi đi; mạng chỉ dùng để tải manifest/APK từ GitHub khi người dùng bật.
  - AC-61 ("technical logs hold no titles, notes, diary text, PIN, codes or keys") được bảo đảm bằng
    BR-UPD-06/07.
