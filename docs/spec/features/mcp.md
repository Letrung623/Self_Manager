---
summary: App AI trên cùng máy Windows (Claude Desktop, Claude Code, Cursor) đọc và sửa dữ liệu Self Manager qua MCP — named pipe chỉ người dùng hiện tại mở được, token đổi mỗi lần mở app, danh sách tool cố định, hoàn lại thay đổi TKB, các việc nhạy cảm chỉ được "nhờ" qua hộp thoại.
code: [crates/mcp/src/, crates/app/src/mcp/mod.rs, crates/app/src/mcp/tools.rs, crates/app/src/mcp/host.rs, crates/app/src/mcp/window.rs, crates/app/src/mcp/connect.rs, crates/app/src/mcp/settings.rs, crates/core/src/ai_undo.rs, ui/src/components/McpSettings.svelte, ui/src/components/AiUndoBar.svelte, ui/src/lib/aiDialog.svelte.ts, ui/src/lib/aiTools.ts, crates/app/windows/hooks.nsh]
tables: [ai_undo, app_meta]
related: [settings.md, timetable.md, backup.md, update-errlog.md, diary.md, ../architecture.md, ../data-model.md, ../commands.md]
---
# Kết nối với app AI (MCP)

## Mục đích

Cho người dùng nhờ trợ lý AI họ đang dùng trên laptop thêm việc, xếp Pomodoro, sửa thời khoá biểu, lộ trình, mục tiêu…
bằng lời nói, mà không cần máy chủ, tài khoản hay mở cổng mạng. MCP (Model Context Protocol) là chuẩn để app AI gọi
"tool" của chương trình khác. Chỉ có trên **Windows**; điện thoại vẫn hưởng thay đổi qua [đồng bộ LAN](sync-pairing.md).

Những gì nhạy cảm (nhật ký, khoá API, đồng bộ, công tắc MCP) AI không chạm được; sao lưu, báo cáo lỗi và nhập TKB từ
file AI chỉ được **nhờ**, người dùng tự làm trong app.

## Hành vi

**Đường đi.** App AI chạy `self-manager-mcp.exe` (cài cạnh app) và nói chuyện với nó qua stdio. Bridge đọc
`mcp-endpoint.json` trong thư mục dữ liệu (tên pipe + token), nối vào app đang chạy qua named pipe
`\\.\pipe\self-manager-mcp-<hex>`, gửi lời chào kèm token, rồi chuyển từng dòng JSON-RPC qua lại. App không mở thì bridge
vẫn trả lời `initialize` (lời dặn "Self Manager chưa mở"), `tools/list` rỗng, gọi tool → lỗi tiếng Việt; khi app mở lại
bridge tự nối và gửi `notifications/tools/list_changed`.

**Cài đặt → "Kết nối với app AI"** (`cd-mcp`, chỉ desktop Windows):
- Công tắc "Cho app AI dùng Self Manager" (`cd-cong-tac-mcp`), **mặc định bật**. Tắt: đóng pipe, xoá file endpoint, ngắt mọi bridge.
- "Tạo khóa mới" (`cd-mcp-khoa-moi`, hỏi trước): mở pipe mới với token mới, bridge giữ token cũ bị ngắt. Tắt công tắc thì nút mờ.
- Mỗi app AI một dòng (`cd-mcp-app-<app>`, app = `claude_desktop` | `claude_code` | `cursor`): chip "Đã kết nối" /
  "Chưa kết nối" / "Chưa thấy trên máy", nút "Kết nối" / "Ngắt kết nối" (`cd-mcp-ket-noi-<app>`). Bấm → hộp xác nhận ghi
  rõ file sẽ đổi và việc sao lưu → đổi → toast (Claude Desktop: "Hãy tắt hẳn rồi mở lại Claude Desktop.").
- **Tự kết nối** (`cd-mcp-tu-ket-noi`): khi công tắc bật, app tự tìm app AI trên máy và kết nối, rồi báo toast "🤖 Đã tự kết nối với <app>." Người dùng
  không phải bấm gì; nút trên từng dòng dùng để ngắt hoặc nối lại.
- "Hoạt động gần đây" (`cd-mcp-hoat-dong`): tối đa 50 thay đổi gần nhất kể từ khi mở app — giờ, tên app AI, việc đã làm
  (`aiToolLabel`), "(không thành công)" nếu lỗi.
- Dòng "ChatGPT chưa hỗ trợ": ChatGPT desktop cần máy chủ trên mạng.

**Mỗi lần AI sửa** (tool ghi/xoá): toast "🤖 <app AI> <việc>" (ví dụ "🤖 Claude Desktop đã thêm một việc") và một dòng
"Hoạt động gần đây". Trang đang mở tự tải lại qua `data_changed` như khi sửa từ máy khác.

**Hoàn lại TKB** ([timetable.md](timetable.md)): trên đầu cả 3 màn Thời khoá biểu, mỗi thay đổi TKB của AI một dải 🤖
(`khu-hoan-lai-ai`, `dai-ai-<id>`): "<app AI> đã <việc> “<lịch>” lúc dd/MM HH:mm · còn N ngày" và "↩ Hoàn lại"
(`nut-hoan-lai-<id>`). Bấm → xác nhận ("Những thay đổi sau lúc đó trong cùng thời khóa biểu cũng mất.") → lịch về như
trước thay đổi đó → toast (kèm số buổi bỏ qua / đầu việc giữ lại nếu có).

**AI nhờ mở hộp thoại.** Tool `ask_user_to_*` đưa cửa sổ lên trước, chuyển sang trang có hộp thoại và hỏi
"🤖 <app AI> nhờ bạn …". Đồng ý → đúng luồng thường: lưu bản dự phòng (hộp mật khẩu), khôi phục (chọn file), xuất báo
cáo lỗi (chọn nơi lưu), nhập TKB từ file (chọn file). AI chỉ nhận một câu cố định.

## Quy tắc

- **BR-MCP-01 Chỉ người dùng này, chỉ máy này.** Pipe có DACL `D:P(A;;GA;;;<SID người dùng>)`, `reject_remote_clients`,
  `first_pipe_instance` (không ai chiếm tên trước được). `mcp-endpoint.json` ghi qua file tạm tạo mới với cùng DACL rồi đổi tên.
  Bridge mở pipe với `SECURITY_IDENTIFICATION` (app không mạo danh được bridge) ([`security.rs`](../../../crates/mcp/src/security.rs)).
- **BR-MCP-02 Token.** 32 byte ngẫu nhiên (64 hex), đổi mỗi lần mở pipe (mở app, bật công tắc, "Tạo khóa mới"). Dòng đầu từ
  bridge phải là `{hello: 1, token, bridge_version}` trong 5 s, ≤ 4096 byte; so token thời gian hằng. Sai token: đóng, không trả lời.
  Khác `WIRE_VERSION`: trả `{ok:false, error:"version"}` để bridge báo cập nhật.
- **BR-MCP-03 Giới hạn.** Tối đa 4 bridge cùng lúc (thứ 5 nhận "bận"); dòng ≤ 1 MB (dài hơn: đóng kết nối); 20 yêu cầu/giây mỗi
  kết nối (vượt thì chậm lại); mỗi lệnh tối đa 10 s (lỗi `-32001`) ([`host.rs`](../../../crates/app/src/mcp/host.rs)).
- **BR-MCP-04 Danh sách tool cố định** ([`tools.rs`](../../../crates/app/src/mcp/tools.rs)), 46 tool, mỗi tool gọi đúng một hàm
  `CoreService` nên mọi quy tắc của app áp dụng y như trên UI. Đọc/thêm/sửa/xoá được: Actually Output (kể cả chịu phạt), Pomodoro
  (kể cả đồng hồ), Thời khoá biểu và đầu việc, Lộ trình, Mục tiêu, cài đặt chung (trừ `first_launch_done`). Tên không có trong
  danh sách → lỗi JSON-RPC `-32602`. Tham số lạ bị từ chối (`deny_unknown_fields`).
- **BR-MCP-05 Vùng cấm.** Không có tool nào cho: nhật ký (kể cả PIN, mã khôi phục), khoá API và AI trên máy, ghép máy/đồng bộ/đổi tên
  máy, công tắc MCP và khoá, mở link của việc, nhập TKB bằng ảnh. Test `no_tool_reaches_a_forbidden_area` giữ điều này.
- **BR-MCP-06 Chỉ được nhờ.** `ask_user_to_save_backup`, `ask_user_to_restore_backup`, `ask_user_to_save_error_report`,
  `ask_user_to_import_timetable_file` không nhận tham số nào, không trả file, mật khẩu hay kết quả. Trang luôn hỏi người dùng trước;
  yêu cầu đến khi đang có hộp xác nhận hoặc hộp chào mừng thì bị bỏ. Mỗi 10 s nhiều nhất một hộp thoại (`dialog_busy`).
- **BR-MCP-07 Hoàn lại TKB** ([`ai_undo.rs`](../../../crates/core/src/ai_undo.rs)). Trước mỗi tool TKB (`create/rename/activate/delete_timetable`,
  `save/delete_event`, `save/delete_category`) app chụp lại lịch liên quan, đầu việc và lịch đang dùng vào `ai_undo`; tool lỗi thì
  bỏ bản chụp. Hoàn lại: dựng lại đầu việc, rồi lịch (lịch AI tạo → trả lịch đang dùng cũ rồi xoá; lịch có sẵn → đổi tên lại, xoá
  buổi thừa, lưu lại buổi khác/thiếu; lịch đã bị xoá → tạo lại), xoá đầu việc AI thêm nếu không còn dùng, trả lịch đang dùng nếu thay
  đổi liên quan. Bản chụp xoá khi dùng hoặc sau 5 ngày (bộ lập lịch).
- **BR-MCP-08 Kết nối** ([`connect.rs`](../../../crates/app/src/mcp/connect.rs)). Tự động (BR-MCP-11) hoặc bằng nút, có hỏi trước. Trước khi đổi,
  file cũ được chép thành `<file>.self-manager-backup`. Chỉ thêm/bỏ mục `self-manager` = `{command: <đường dẫn bridge>, args: []}`
  dưới `mcpServers`; mục khác giữ nguyên; file không phải object JSON thì không đụng (`config_not_json`). Ghi qua file tạm rồi đổi tên.
  - Claude Desktop: `claude_desktop_config.json` trong `%APPDATA%\Claude`, hoặc của bản Microsoft Store: `%LOCALAPPDATA%\Claude-Data\claude_*` và
    `%LOCALAPPDATA%\Packages\Claude_*\LocalCache\Roaming\Claude`. Có nhiều file thì chọn file sửa gần nhất.
  - Cursor: `%USERPROFILE%\.cursor\mcp.json`.
  - Claude Code: lệnh `claude mcp add-json --scope user self-manager …` / `claude mcp remove --scope user self-manager`
    (Claude Code tự ghi `~/.claude.json`, tránh hai bên cùng ghi). Không thấy lệnh `claude` → `claude_not_found`.
  - Không thấy bridge cạnh app → `bridge_missing`. Bản debug với `SELF_MANAGER_TEST_DIR` sửa thư mục giả `<test dir>\home`, không bao giờ
    đụng cài đặt thật.
- **BR-MCP-09 AI không tự mở cửa.** Công tắc, "Tạo khóa mới", Kết nối/Ngắt chỉ có Tauri command cho trang; không có tool MCP nào tới chúng. Việc tự kết nối do app quyết định, AI không gọi được.
- **BR-MCP-10 Hoạt động gần đây không chứa nội dung.** Mỗi dòng chỉ có thời điểm, tên app AI (≤ 64 ký tự, do app AI tự khai), tên tool,
  thành công hay không; giữ trong RAM, 50 dòng, mất khi tắt app. Tool chỉ đọc không được ghi.

- **BR-MCP-11 Tự kết nối** ([`settings.rs`](../../../crates/app/src/mcp/settings.rs)). Quét lần đầu 8 s sau khi mở app, rồi mỗi 5 phút, chỉ khi công tắc MCP bật.
  App AI đã cài mà chưa có mục `self-manager`, hoặc mục trỏ tới bridge không còn tồn tại, được kết nối theo đúng BR-MCP-08 (có sao lưu, file hỏng thì
  không đụng). Người dùng đã bấm "Ngắt kết nối" thì **không bao giờ** tự nối lại. Kết nối lỗi: thử lại ở lần mở app sau. Bản debug không có
  `SELF_MANAGER_TEST_DIR` không quét, để không sửa cài đặt thật.

## Trạng thái & lỗi

| Tình huống | Kết quả |
|---|---|
| App chưa mở / công tắc tắt | Bridge: `tools/list` rỗng, gọi tool → "Self Manager chưa mở…" (`-32000`) |
| Token sai | Kết nối bị đóng, bridge báo không vào được |
| Bản bridge khác `WIRE_VERSION` | "Hãy cập nhật Self Manager" |
| Quá 4 bridge | Bridge thứ 5: "đang bận" |
| Tool vi phạm quy tắc app | `isError: true`, text "<thông báo tiếng Việt> (code: X, reason: y)" |
| Gọi `ask_user_to_*` lần hai trong 10 s | `dialog_busy` |
| Cửa sổ chưa sẵn sàng | `no_window` |
| Kết nối: file config hỏng / thiếu bridge / thiếu `claude` | `config_not_json` / `bridge_missing` / `claude_not_found`, không đổi gì |

## Dữ liệu

- `ai_undo` — chỉ ở máy, không đồng bộ, không sao lưu ([data-model.md](../data-model.md)).
- `app_meta.mcp_enabled` — `"0"` là tắt; không có dòng là bật.
- `app_meta.mcp_link:<app>` — `"1"` đã kết nối, `"0"` người dùng đã ngắt (không tự nối lại); không có dòng là chưa từng kết nối.
- `mcp-endpoint.json` trong thư mục dữ liệu (`%APPDATA%\app.selfmanager.desktop`): `{version, pipe, token, pid}`, xoá khi đóng pipe/thoát app.

## Commands

`mcp.status`, `mcp.setEnabled`, `mcp.newKey`, `mcp.connect`, `aiUndo.list`, `aiUndo.restore` — xem [commands.md](../commands.md).
Sự kiện: `ai_activity`, `ai_dialog_request`, `ai_app_linked`.

## Giao diện

[`McpSettings.svelte`](../../../ui/src/components/McpSettings.svelte) trong Cài đặt; [`AiUndoBar.svelte`](../../../ui/src/components/AiUndoBar.svelte)
(class `.dai-ai`) trên trang Thời khoá biểu; [`aiDialog.svelte.ts`](../../../ui/src/lib/aiDialog.svelte.ts) cho hộp "nhờ";
toast trong `App.svelte`.

## Kiểm thử

- `cargo test -p self_manager_mcp` (wire, endpoint, DACL, bridge với app giả và pipe thật).
- `cargo test -p self_manager_app --lib mcp` (danh sách tool, vùng cấm, JSON-RPC, pipe/token/giới hạn, kết nối, hoạt động, hộp thoại).
- `cargo test -p self_manager_core --test ai_undo`.
- `npm --prefix ui test` (`aiDialog.test.ts`, `mcpSettings.test.ts`, phần AI undo trong `pages.test.ts`).
- App thật: [.claude/skills/verify-self-manager/features/ai-apps.md](../../../.claude/skills/verify-self-manager/features/ai-apps.md)
  (`verify.ps1 mcp`).

## Ghi chú

- Bản cài: `build.beforeBundleCommand` build bridge bản release; hook NSIS [`hooks.nsh`](../../../crates/app/windows/hooks.nsh)
  chép nó vào thư mục cài, tắt bridge cũ đang chạy trước khi cài/gỡ.
- Tắt app kiểu cưỡng bức (kill) để lại `mcp-endpoint.json` cũ; vô hại vì pipe trong đó đã chết, lần mở sau ghi đè.
- Hoàn lại không chạy trong một giao dịch: lỗi giữa chừng có thể để lại lịch nửa chừng (bản chụp vẫn còn, bấm lại được).
  Buổi dựng lại có id mới; buổi chưa đủ thông tin (đang chờ rà soát) bị bỏ qua và được đếm.
- ChatGPT desktop chưa hỗ trợ vì chỉ nhận máy chủ MCP từ xa.
