# AI apps (MCP)

An AI app on the same Windows computer (Claude Desktop, Claude Code, Cursor, Gemini CLI, Antigravity)
starts the bridge `self-manager-mcp.exe`, which reaches the running app over an
owner-only named pipe. The AI can read and change tasks, Pomodoro, timetables,
roadmap, goals and general settings. It cannot reach the diary, AI keys, sync
or the connection itself. For a backup, the error report or a timetable file, the AI can only
ask: the app asks the user, who finishes the usual dialog.

## Sub-features

- `mcp-tools` lists 47 tools and changes data. A change shows up in the UI at once.
- `mcp-refused` refuses forbidden tools (`diary_get` is unknown) and app rules (an `important` task without `due_at` returns `due_required`).
- `mcp-timetable` changes timetables, events and categories. The page shows the result and a toast, and no undo strip (`[data-id=khu-hoan-lai-ai]` was removed on 2026-12-25; the core still keeps the snapshots in `ai_undo`).
- `mcp-auto` connects installed AI apps without a click: 8 s after start, then every 5 minutes. It is always on and has no section in Cài đặt. One toast names every new app (`🤖 Đã tự kết nối với <apps>.`, plus a restart hint for Claude Desktop and Antigravity), and `app_meta` has `mcp_link:<app> = 1`. Each successful AI change also toasts `🤖 <client> <việc>`; `ask_user_to_*` calls do not.
- `mcp-dialog` covers the `ask_user_to_*` tools. They bring the window forward, switch to the owning page and ask `🤖 <client> nhờ bạn …`. On yes, the usual dialog or native picker opens.

## How to get to it (user POV)

- Self Manager adds itself to the installed AI apps. The bridge finds the app through `mcp-endpoint.json` in the data folder. Only the user who runs the app can open the pipe.
- Dialog requests land on Cài đặt (backup save or restore, error report) or on Thời khóa biểu (file import).

## Driving it with playwright-cli

Preconditions:

- Fresh instance `a`, doctor all `ok`, welcome dialog closed. A request that arrives while the welcome dialog or any confirm dialog is open is dropped.
- Calls go through the real bridge with `verify.ps1 mcp <file>`. The file holds one call per line, `{"tool": "...", "arguments": {...}}`. The action builds the bridge and sends `initialize` as `-Client` (default `Claude Desktop`). It prints one JSON line per call with `ok` and either `result` or `error`. It uses a file because PowerShell 5.1 mangles quotes in native arguments.

- **Tools and refusals.** Write a calls file with `get_current_time`, then `add_task` `{"title":"Nộp báo cáo","quadrant":"inbox"}`, then `add_task` `{"title":"x","quadrant":"important"}`, then `diary_get`.
  Result: the output shows `{"tools": 47}`. The second `add_task` fails with `… reason: due_required`, and `diary_get` fails with `Unknown tool: diary_get`. `Nộp báo cáo` appears in `[data-id=cot-nhap-nhanh]` without a reload.
  `verify.ps1 db "select title, quadrant from task where deleted_at is null"` lists only `Nộp báo cáo`.
- **Timetable.** Send `create_timetable` `{"name":"HK2 (AI)"}`, `save_category` `{"name":"Học","color":2}`, then, in a second file with the ids from the first output, `save_event` `{"timetable_id":…,"category_id":…,"weekday":1,"start":"08:00","end":"09:30","note":"Toán"}`, another at `10:00`–`11:00` with the note `Lý`, and `activate_timetable` `{"id":…}`. The same hours twice fail with `event_overlap`. In a third file, `delete_event` with the id of the second event.
  Result: Thời khóa biểu shows the week of `HK2 (AI)` with `Toán` only, and no `Hoàn lại`. `verify.ps1 db "select action from ai_undo"` returns six rows.
- **Auto-connect.** A debug instance edits a pretend home `<data folder>\home`, never the real configs (`data:` line of `start`). Within 8 s of `start`, or before the next 5-minute scan, create in `home`: `.cursor\x.txt`, `AppData\Roaming\Claude\x.txt`, `.gemini\settings.json` with `{"theme":"x"}` and `.gemini\antigravity\x.txt` (a file in each; empty folders once vanished from `%TEMP%` mid-run). Claude Code uses the real `claude` CLI with `CLAUDE_CONFIG_DIR=<data folder>\home\.claude`.
  Result: `.cursor\mcp.json`, `claude_desktop_config.json`, `.gemini\settings.json` (still with `theme`) and `.gemini\config\mcp_config.json` hold `mcpServers.self-manager` with a plain `C:\…\self-manager-mcp.exe` path, a file that existed gets a `.self-manager-backup` copy, `select key,value from app_meta where key like 'mcp_link%'` lists each app with `1`, and `[data-id=cd-mcp]` does not exist in Cài đặt.
- **Dialog request.** Send `ask_user_to_save_backup`.
  Result: the output is `{"opened": true, "note": …}` with no file or outcome. The page switches to Cài đặt and `role=dialog` shows `Lưu bản dự phòng?` with `🤖 Claude Desktop nhờ bạn lưu bản dự phòng ra file…`. `Tiếp tục` opens `[data-id=o-xuat-sao-luu]` ([Backup](./backup.md)). Within 10 s, a second request fails with `dialog_busy`. A call with an argument (`{"path":"C:/x"}`) fails with `invalid_arguments` and opens nothing.
- **Proof.** Save the `verify.ps1 mcp` output, the confirm dialog, and the DB rows in `target/verify-evidence/ai-apps/`.

## Gotchas

- Auto-connect needs `target/debug/self-manager-mcp.exe`. `start` does not build the bridge, so on a clean checkout nothing connects until the first `verify.ps1 mcp` run builds it.
- `verify.ps1 stop` kills the app, so `mcp-endpoint.json` is left behind. Its pipe is dead, and the next start writes a new file with a new token.
- Each `verify.ps1 mcp` run is a new bridge connection with a new session. Ids from one run must be pasted into the next file.
- Confirming `ask_user_to_import_timetable_file`, backup restore or the error report opens a native picker that CDP cannot drive. Stop at the confirm, or choose `Hủy`. `ask_user_to_save_backup` can be driven to the end.
- The active timetable is the `setting` row `active_timetable_id`, not an `app_meta` key.
- Running Claude Code with a fresh `CLAUDE_CONFIG_DIR` makes it write its own first-run keys into that `.claude.json`. That is expected.
