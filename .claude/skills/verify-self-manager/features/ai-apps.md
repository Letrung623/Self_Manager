# AI apps (MCP)

An AI app on the same Windows computer (Claude Desktop, Claude Code, Cursor)
starts the bridge `self-manager-mcp.exe`, which reaches the running app over an
owner-only named pipe. The AI can read and change tasks, Pomodoro, timetables,
roadmap, goals and general settings. It cannot reach the diary, AI keys, sync
or the MCP switch. Every AI timetable change can be undone from the Thời khóa
biểu page. For a backup, the error report or a timetable file, the AI can only
ask: the app asks the user, who finishes the usual dialog.

## Sub-features

- `mcp-tools` lists 46 tools and changes data. A change shows up in the UI at once.
- `mcp-refused` refuses forbidden tools (`diary_get` is unknown) and app rules (an `important` task without `due_at` returns `due_required`).
- `mcp-undo` shows one 🤖 strip per AI timetable change (`[data-id=khu-hoan-lai-ai]`) with `↩ Hoàn lại`. Undo asks first, then puts that timetable back as it was before the change.
- `mcp-settings` is the Cài đặt section `[data-id=cd-mcp]`: switch `[data-id=cd-cong-tac-mcp]`, `[data-id=cd-mcp-khoa-moi]` (Tạo khóa mới, asks first), one row per AI app `[data-id=cd-mcp-app-<app>]` with `[data-id=cd-mcp-ket-noi-<app>]` (`claude_desktop`, `claude_code`, `cursor`), and `[data-id=cd-mcp-hoat-dong]` (recent AI changes, reads are not listed). Each successful AI change also toasts `🤖 <client> <việc>`; `ask_user_to_*` calls do not.
- `mcp-auto` connects installed AI apps without a click: 8 s after start, then every 5 minutes. Toast `🤖 Đã tự kết nối với <app>.` (Claude Desktop's also asks for a restart of that app), and `app_meta` has `mcp_link:<app> = 1`. After `Ngắt kết nối` it is `0` and the app is left alone.
- `mcp-dialog` covers the `ask_user_to_*` tools. They bring the window forward, switch to the owning page and ask `🤖 <client> nhờ bạn …`. On yes, the usual dialog or native picker opens.

## How to get to it (user POV)

- The user adds Self Manager to their AI app. The bridge finds the app through `mcp-endpoint.json` in the data folder. Only the user who runs the app can open the pipe.
- Undo strips are at the top of every Thời khóa biểu screen (`[data-id=menu-thoi-khoa-bieu]`). Each strip reads `<client> đã <việc> “<lịch>” lúc dd/MM HH:mm`, with a chip `còn N ngày`. Its button is `[data-id=nut-hoan-lai-<id>]`.
- Dialog requests land on Cài đặt (backup save or restore, error report) or on Thời khóa biểu (file import).

## Driving it with playwright-cli

Preconditions:

- Fresh instance `a`, doctor all `ok`, welcome dialog closed. A request that arrives while the welcome dialog or any confirm dialog is open is dropped.
- Calls go through the real bridge with `verify.ps1 mcp <file>`. The file holds one call per line, `{"tool": "...", "arguments": {...}}`. The action builds the bridge and sends `initialize` as `-Client` (default `Claude Desktop`). It prints one JSON line per call with `ok` and either `result` or `error`. It uses a file because PowerShell 5.1 mangles quotes in native arguments.

- **Tools and refusals.** Write a calls file with `get_current_time`, then `add_task` `{"title":"Nộp báo cáo","quadrant":"inbox"}`, then `add_task` `{"title":"x","quadrant":"important"}`, then `diary_get`.
  Result: the output shows `{"tools": 46}`. The second `add_task` fails with `… reason: due_required`, and `diary_get` fails with `Unknown tool: diary_get`. `Nộp báo cáo` appears in `[data-id=cot-nhap-nhanh]` without a reload.
  `verify.ps1 db "select title, quadrant from task where deleted_at is null"` lists only `Nộp báo cáo`.
- **Undo.** Send `create_timetable` `{"name":"HK2 (AI)"}`, `save_category` `{"name":"Học","color":2}`, then, in a second file with the ids from the first output, two `save_event` calls (`{"timetable_id":…,"category_id":…,"weekday":1,"start":"08:00","end":"09:30","note":"Toán"}`) and `activate_timetable`. In a third file, `delete_event` with the id of the second event.
  Result: Thời khóa biểu shows six strips, newest first. The top one reads `Claude Desktop đã xóa sự kiện trong “HK2 (AI)” …`. Click its button `[data-id=khu-hoan-lai-ai] [data-id^=nut-hoan-lai-] >> nth=0`, then `role=dialog >> role=button[name="Hoàn lại"]`.
  `verify.ps1 db "select note from event where deleted_at is null"` lists both events again, and that strip is gone. Undoing the `đã tạo` strip (`>> nth=-1`) deletes the timetable even while it is active: `select deleted_at is not null as gone from timetable` returns `gone: 1`.
- **Settings.** A debug instance edits a pretend home `<data folder>\home`, never the real configs (`data:` line of `start`). Create `home\.cursor` and `home\AppData\Roaming\Claude` there first, so Cursor and Claude Desktop count as installed (put a file in each; empty folders once vanished from `%TEMP%` mid-run), then open Cài đặt. Folders that exist before a scan connect by themselves; press `Ngắt kết nối` first to drive the button. Claude Code uses the real `claude` CLI with `CLAUDE_CONFIG_DIR=<data folder>\home\.claude`. Click `Kết nối`, confirm, then read the config file: only `mcpServers.self-manager` is added, with a plain `C:\…\self-manager-mcp.exe` path, and an existing file gets a `.self-manager-backup` copy. Switch off → `mcp-endpoint.json` disappears and `app_meta.mcp_enabled = '0'`; a `verify.ps1 mcp` run then lists 0 tools. `Tạo khóa mới` rewrites the file with a new token.
- **Dialog request.** Send `ask_user_to_save_backup`.
  Result: the output is `{"opened": true, "note": …}` with no file or outcome. The page switches to Cài đặt and `role=dialog` shows `Lưu bản dự phòng?` with `🤖 Claude Desktop nhờ bạn lưu bản dự phòng ra file…`. `Tiếp tục` opens `[data-id=o-xuat-sao-luu]`. Within 10 s, a second request fails with `dialog_busy`. A call with an argument (`{"path":"C:/x"}`) fails with `invalid_arguments` and opens nothing.
- **Proof.** Save the `verify.ps1 mcp` output, a snapshot of `[data-id=khu-hoan-lai-ai]` before and after the undo, the confirm dialog, and the DB rows in `target/verify-evidence/ai-apps/`.

## Gotchas

- Auto-connect needs the switch on and `target/debug/self-manager-mcp.exe`. `start` does not build the bridge, so on a clean checkout nothing connects until the first `verify.ps1 mcp` run builds it.
- `verify.ps1 stop` kills the app, so `mcp-endpoint.json` is left behind. Its pipe is dead, and the next start writes a new file with a new token.
- Each `verify.ps1 mcp` run is a new bridge connection with a new session. Ids from one run must be pasted into the next file.
- Confirming `ask_user_to_import_timetable_file`, backup restore or the error report opens a native picker that CDP cannot drive. Stop at the confirm, or choose `Hủy`. `ask_user_to_save_backup` reaches the app's own password dialog before the native picker.
- Undo strips live five days. Undoing an older strip also undoes later changes to the same timetable, and rebuilds the timetable if it was deleted since.
- The active timetable is the `setting` row `active_timetable_id`, not an `app_meta` key.
- Running Claude Code with a fresh `CLAUDE_CONFIG_DIR` makes it write its own first-run keys into that `.claude.json`. That is expected.
