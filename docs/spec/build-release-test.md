---
summary: Cách chạy dev, build, kiểm thử và phát hành Self Manager trên Windows và Android; bố cục test, script verify, khoá ký, cách đánh phiên bản.
code: [crates/app/tauri.conf.json, crates/app/tauri.android.conf.json, crates/app/gen/android/app/build.gradle.kts, crates/app/src/update.rs, scripts/verify.ps1, scripts/android.ps1, scripts/release-android.ps1, ui/package.json, ui/vite.config.ts, Cargo.toml]
related: [architecture.md, commands.md, overview.md]
---
# Build, kiểm thử, phát hành

Mọi lệnh chạy từ thư mục gốc repo, trên Windows. Repo **không có CI** (không có `.github/`):
kiểm thử và phát hành đều chạy tay trên máy của chủ dự án.

## Công cụ cần có

| Mục đích | Cần |
|---|---|
| Mọi việc | Rust (edition 2024), Node.js + npm, `npm --prefix ui ci` một lần |
| Bản Windows | WebView2 (có sẵn trên Windows 10/11), bộ build MSVC |
| Bản Android | Android SDK ở `%LOCALAPPDATA%\Android\Sdk` có NDK, JDK của Android Studio (`C:\Program Files\Android\Android Studio\jbr`), target Rust `x86_64-linux-android` / `aarch64-linux-android` |
| Kiểm chứng trên app thật | `playwright-cli`, Python (đọc DB chỉ-đọc trong `verify.ps1 db`) |

## Chạy dev

**Windows**

```powershell
npm --prefix ui ci
npm --prefix ui run tauri dev     # tauri.conf.json tự chạy Vite ở http://localhost:1420
```

- `beforeDevCommand` / `beforeBuildCommand` dùng `npm.cmd`, nên cấu hình hiện chỉ chạy trên Windows.
- Vite cố định cổng 1420 (`strictPort`), bỏ theo dõi `crates/`.
- Dữ liệu dev mặc định nằm cùng chỗ bản cài thật (`%APPDATA%\app.selfmanager.desktop\`). Để tách,
  đặt `SELF_MANAGER_TEST_DIR=<thư mục>` (chỉ bản debug): dữ liệu và kho khoá đều tách riêng, và
  plugin single-instance tắt nên chạy được nhiều bản cùng lúc.
- Xem vỏ điện thoại trên máy tính: trong devtools đặt `localStorage["sm-mobile"] = "1"` rồi tải lại
  (chỉ khi trang lấy từ Vite dev).

- `[profile.dev]` trong [`Cargo.toml`](../../Cargo.toml) chỉ giữ số dòng, bỏ debug info của thư viện, để `target/` không phình
  tới hơn 20 GB. Cần debug từng biến thì tạm đặt `debug = true`. Dọn bản build cũ: `cargo clean --profile dev`.

**Android** — qua [`scripts/android.ps1`](../../scripts/android.ps1):

| Lệnh | Việc |
|---|---|
| `./scripts/android.ps1 build` | APK debug cho emulator (x86_64) → `target/android/SelfManager-emulator-debug.apk` |
| `./scripts/android.ps1 build -Target aarch64` | APK debug cho điện thoại thật → `target/android/SelfManager-arm64-debug.apk` |
| `./scripts/android.ps1 build -Version 0.1.1` | Build với số phiên bản khác (để thử tự cập nhật) |
| `./scripts/android.ps1 install` | `adb install -r` APK vừa build lên đúng một thiết bị adb |
| `./scripts/android.ps1 attach` / `detach` | Mở app, forward WebView devtools, gắn `playwright-cli` phiên `phone` |

Script tự đặt `JAVA_HOME`, `ANDROID_HOME`, `NDK_HOME` (NDK mới nhất), tắt debug symbol để APK nhỏ,
xoá `.so` của target kia trước khi build, ghi log vào `target/android-build-<target>.log`. Bên dưới
là `npx tauri android build --debug --apk --target <t> --ci`. APK debug cho phép devtools, **không
bao giờ phát hành**.

## Kiểm tra trước khi commit

```powershell
cargo test --workspace          # test Rust (core + app)
npm --prefix ui run check       # svelte-check, kiểm kiểu TS
npm --prefix ui test            # vitest (jsdom)
```

- Profile dev build `argon2`, `blake2`, `chacha20*` với `opt-level = 3` (trong `Cargo.toml` gốc)
  vì Argon2id chưa tối ưu làm test chạy rất lâu.
- `cargo test` cũng xuất lại kiểu TS của `ts-rs` vào `crates/core/bindings/`. Có diff ở đó thì
  commit kèm. UI **không** dùng các file này (`ui/src/lib/types.ts` viết tay) nên vẫn phải sửa tay
  `types.ts` khi đổi struct trả về.
- Tra code nhanh: nếu có `graphify-out/graph.json` (không commit, nằm trong `.gitignore`) thì
  dùng `graphify` theo `CLAUDE.md`.

## Bố cục test

| Chỗ | Nội dung |
|---|---|
| `crates/core/src/**`, `crates/app/src/**` | Unit test `#[cfg(test)]` ngay trong module (tổng 19 test, ví dụ trong `update.rs`, `phone.rs`) |
| [`crates/core/tests/core_rules.rs`](../../crates/core/tests/core_rules.rs) | Luật Actually Output, phạt, Pomodoro, TKB, lộ trình, mục tiêu (27 test) |
| `crates/core/tests/diary_backup.rs` | Nhật ký và sao lưu (11) |
| `crates/core/tests/sync.rs` | Ghép máy, đồng bộ, gộp, huỷ phạt oan (12) |
| `crates/core/tests/import.rs`, `ai.rs`, `ai_agents.rs` | Nhập TKB (2), AI qua khoá API với `FakeWeb` (5), AI cài sẵn với `FakeAgents` (7) |
| `crates/core/tests/error_log.rs` | Nhật ký lỗi: chỉ giữ token, xoay file (6) |
| `crates/core/tests/fixtures/` | TKB **tổng hợp** của hai bố cục trường (`grid.*`, `list.*`: html, pdf, xlsx, png 1000/1300 px), `plain.csv`, `week.ics`. Không có dữ liệu sinh viên thật |
| [`crates/app/tests/contracts.rs`](../../crates/app/tests/contracts.rs) | Gọi lệnh qua `dispatch_json` và kiểm kết quả/lỗi theo JSON Schema trong `WebNOcode_DesignSystem.commands.json`; `every_contract_command_is_dispatched` (7) |
| `crates/app/tests/import_files.rs` | AC-28/AC-29: nhập bố cục trường offline, ảnh chỉ sang AI (3) |
| `crates/app/tests/error_log.rs` | Bản ghi lỗi từ trang, panic, báo cáo không lộ tên máy (4) |
| `crates/app/tests/real_agent.rs` | Đọc ảnh bằng AI thật đã cài; bỏ qua trừ khi đặt `SM_REAL_AGENT=claude` (dùng tài khoản AI của chủ máy) |
| `ui/src/tests/` | `pages.test.ts`, `mobile.test.ts`, `format.test.ts`, `errorLog.test.ts`; `fakeCore.ts` thay transport của `api.ts` để test không cần Rust |

Test core dựng service bằng `Platform::fake_windows()` + `CoreService::open_in_memory`, đồng hồ giả
mặc định Thứ 4 16/12/2026 13:00 (UTC+7) — đúng mốc trong tiêu chí nghiệm thu của spec gốc.

## Kiểm chứng trên app thật

Dùng skill [`verify-self-manager`](../../.claude/skills/verify-self-manager/SKILL.md) và
[`scripts/verify.ps1`](../../scripts/verify.ps1). App được đọc dưới dạng cây accessibility (chữ),
không chụp màn hình.

| Lệnh | Việc |
|---|---|
| `verify.ps1 start [-Name b -Port 9333]` | `npm ci` nếu thiếu, `cargo build -p self_manager_app` (debug), chạy Vite nếu chưa có, mở app với thư mục dữ liệu mới trong `%TEMP%\self-manager-verify\<name>\run-<giờ>`, bật CDP cho WebView2, gắn `playwright-cli` phiên `<name>` |
| `verify.ps1 doctor` | Kiểm: đúng binary của repo, binary mới hơn mã Rust, cổng CDP đúng instance, trang lấy từ Vite, DB đã migrate |
| `verify.ps1 db "select ..."` | Đọc DB của instance (chỉ `SELECT`/`WITH`/`PRAGMA`) |
| `verify.ps1 focus` | Đưa cửa sổ instance lên trước (tránh tự khoá nhật ký sau 60 s mất focus) |
| `verify.ps1 stop [-Name b \| -All]` | Dừng app, gỡ playwright, dừng Vite khi không còn instance |

- Từ bash phải gọi `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/verify.ps1 ... > file`
  rồi đọc file; không pipe (xem SKILL.md).
- Công thức kiểm chứng từng tính năng nằm trong `.claude/skills/verify-self-manager/features/*.md`;
  bằng chứng lưu ở `target/verify-evidence/<feature>/`.
- Android: phần cuối SKILL.md (emulator `Medium_Phone_API_37.0` hoặc điện thoại qua wireless
  debugging; DB đọc bằng `adb shell run-as app.selfmanager.android`).

## Phiên bản

- Nguồn duy nhất là `"version"` trong [`crates/app/tauri.conf.json`](../../crates/app/tauri.conf.json)
  (hiện `0.3.0`). App đọc nó qua `app.package_info().version` (cập nhật, báo cáo lỗi). Android lấy
  `versionName`/`versionCode` từ `tauri.properties` do Tauri sinh lúc build (không commit).
- `version` trong `Cargo.toml` (workspace, `0.1.0`) và `ui/package.json` (`0.1.0`) **không** được
  nâng theo.
- Mỗi bản phát hành: một commit `chore: release X.Y.Z` chỉ đổi `tauri.conf.json`, và tag git
  `vX.Y.Z` (đã có `v0.2.0`, `v0.2.1`, `v0.3.0`). Bản tự cập nhật chỉ nhận dạng `X.Y.Z` thuần (không
  hậu tố `-beta`).

## Phát hành Windows

```powershell
npm --prefix ui ci
npm --prefix ui run tauri -- build
```

- Bộ cài NSIS: `target\release\bundle\nsis\Self Manager_<version>_x64-setup.exe` (`bundle.targets:
  ["nsis"]`). Đóng gói kèm `resources/reading/*.dll` (pdfium + runtime MSVC) và giấy phép pdfium.
- Cầu nối MCP `self-manager-mcp.exe` ([mcp.md](features/mcp.md)): `build.beforeBundleCommand` build nó bản release,
  hook NSIS [`crates/app/windows/hooks.nsh`](../../crates/app/windows/hooks.nsh) chép vào thư mục cài (cạnh
  `self_manager_app.exe`) và tắt bridge cũ đang chạy trước khi cài/gỡ. Không dùng `externalBin`/`resources`
  vì `tauri-build` đòi file có sẵn cả khi `cargo build` bản dev.
- Không có chữ ký số trả phí: SmartScreen có thể cảnh báo ("More info" → "Run anyway").
- Bản release không mở console (`windows_subsystem = "windows"` trong `main.rs`); `app.manifest`
  nhúng qua `build.rs`.
- **Phát hành thật phải dùng [`release-windows.ps1`](../../scripts/release-windows.ps1)**, không dùng lệnh trên: nó hỏi mật khẩu khoá
  cập nhật, build với `windows/release.conf.json` (`createUpdaterArtifacts`), rồi xuất
  `target/release-windows/<version>/` gồm bộ cài và `windows-latest.json`. Đính kèm **cả hai** vào release `v<version>`.

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\release-windows.ps1 -Version 0.4.2
```

- Khoá cập nhật: `D:\Self_Manager\Keys\selfmanager-update.key`, tạo một lần bằng `-NewKey`, **ngoài repo**. Mất khoá hoặc mật
  khẩu thì các máy đã cài không nhận bản mới nữa, phải cài tay.
- **Mỗi release phải có đủ bốn file** (APK, `android-latest.json`, bộ cài, `windows-latest.json`): app tìm manifest trong release
  "latest", thiếu file nào thì máy loại đó không thấy bản mới. Đăng bản nháp, đủ file rồi mới publish.

## Phát hành Android

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\release-android.ps1 -Version 0.3.0
```

[`release-android.ps1`](../../scripts/release-android.ps1) làm lần lượt:

1. Ghi `version` mới vào `tauri.conf.json`.
2. Hỏi mật khẩu keystore (giữ trong tiến trình, xoá biến môi trường sau khi build), đặt
   `SM_KEYSTORE`, `SM_KEY_ALIAS`, `SM_KEYSTORE_PASSWORD` cho
   [`build.gradle.kts`](../../crates/app/gen/android/app/build.gradle.kts) (thêm `SM_KEY_PASSWORD`
   nếu khoá có mật khẩu riêng). Keystore mặc định `D:\Self_Manager\Keys\selfmanager-release.jks`,
   alias `selfmanager` — **nằm ngoài repo, không bao giờ commit**.
3. `npx tauri android build --apk --target aarch64 --ci` (chỉ arm64).
4. Kiểm chữ ký bằng `apksigner`; dừng nếu APK ký bằng khoá debug.
5. Xuất `target/release-android/<version>/SelfManager-<version>.apk` và `android-latest.json`
   `{ version, apk_url, sha256 }`.

`-SkipBuild` dùng lại APK lần trước, chỉ kiểm, chép và viết manifest. Sau đó làm tay trên GitHub:
tạo release tag `v<version>`, đính kèm cả hai file, đánh dấu "latest", commit `tauri.conf.json`.

**Tự cập nhật trên điện thoại** ([`update.rs`](../../crates/app/src/update.rs)): khi công tắc bật và
có quyền cài APK, lúc mở app nếu đã quá 24 giờ từ lần kiểm trước và đang dùng mạng không tính phí
(`unmetered`), app tải
`https://github.com/Letrung623/Self_Manager/releases/latest/download/android-latest.json`, chỉ
chấp nhận HTTPS tới `github.com`, `objects.githubusercontent.com`,
`release-assets.githubusercontent.com` (kể cả mỗi bước redirect, tối đa 5), so phiên bản, tải APK
(≤ 200 MB), kiểm SHA-256 rồi nhờ `SelfUpdatePlugin.install`. Android từ chối APK không cùng khoá ký.
Bản debug được dùng `SM_UPDATE_MANIFEST_URL` (đặt lúc build) và `http://10.0.2.2` /
`http://127.0.0.1` để thử. Chi tiết luật ở `features/update-errlog.md`.

## Báo cáo build

[`BUILD_REPORT.md`](../../BUILD_REPORT.md) ở gốc repo là báo cáo của bản Windows đầu tiên (ngày
17/12/2026, bản 0.1.0): cách cài, đã làm/chưa làm, kết quả test lúc đó và các chỗ làm khác tài liệu.
Đây là tài liệu lịch sử, không được cập nhật theo từng bản; số liệu trong đó có thể đã cũ.

## Ghi chú lệch spec gốc

- Spec gốc nói Android 10 trở lên; `build.gradle.kts` đặt `minSdk = 24` (Android 7.0),
  `targetSdk = 37`.
- Không có `fixtures/` ở gốc repo; fixture nằm trong `crates/core/tests/fixtures/`.
- Spec gốc không nói tới tự cập nhật; app có tự cập nhật **chỉ cho Android**, Windows thì không.
- Bản Android release chỉ build cho arm64 (`aarch64`).
- APK ký bằng một khoá tự tạo giữ ngoài repo, đúng gợi ý spec gốc; bộ cài Windows không ký.
