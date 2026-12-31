---
summary: Tra cứu mọi Tauri command đã đăng ký (tên, input, kết quả, việc làm, file tính năng), lớp bọc ui/src/lib/api.ts và các sự kiện core gửi lên UI.
code: [crates/app/src/lib.rs, crates/app/src/commands.rs, ui/src/lib/api.ts, crates/core/src/service.rs]
related: [architecture.md, data-model.md]
---
# Tra cứu command

Có **130** command trong `invoke_handler` của [`lib.rs`](../../crates/app/src/lib.rs), tất cả định
nghĩa trong [`commands.rs`](../../crates/app/src/commands.rs). Đây là bảng tra cứu; luật và lỗi chi
tiết của từng lệnh nằm trong file tính năng ở cột cuối.

## Quy ước gọi

- **Tên.** UI dùng tên có dấu chấm (`task.move`); [`api.ts`](../../ui/src/lib/api.ts) đổi thành gạch
  dưới (`task_move`) khi `invoke`. Tên Rust giữ camelCase sau dấu gạch (`smallTask_setDone`).
- **Tham số.** Mọi lệnh nhận đúng một đối số `input` (object). Trường thừa bị từ chối
  (`deny_unknown_fields`). Lệnh không cần dữ liệu thì gửi `{}` hoặc bỏ trống.
- **Kết quả rỗng** là `{}`.
- **Lỗi** là `AppError { code, message, details }` — xem [architecture.md](architecture.md#mô-hình-lỗi).
  Lệnh nào cũng có thể trả `IO`.
- **Lệnh "đ"** (cột Kiểu) là lệnh điều phối: Rust nhận `Option<Value>` rồi gọi `dispatch_json`; lỗi
  giải mã input thành `VALIDATION` `invalid_input`. Lệnh còn lại gọi thẳng `CoreService`.
- Cột **Kết quả** dùng tên kiểu Rust; kiểu TS cùng tên nằm trong
  [`ui/src/lib/types.ts`](../../ui/src/lib/types.ts) (riêng `Device` ở TS tên `PairedDevice`).

## Actually Output và phạt

| Lệnh | Kiểu | Input | Kết quả | Việc làm | File |
|---|---|---|---|---|---|
| `task.list` | | `done_cursor?` | `TaskListResponse` | 4 ô + inbox, trang việc xong (50/trang), phạt đang chờ. Có thể chạy luật và phát `penalty_created` | [actually-output](features/actually-output.md) |
| `task.create` | | `title` | `Task` | Tạo việc ở cột nhập nhanh | [actually-output](features/actually-output.md) |
| `task.update` | | `id`, `patch: TaskPatch` | `Task` | Sửa các trường của việc | [actually-output](features/actually-output.md) |
| `task.reorder` | | `id`, `after_id` (null = lên đầu) | `Task` | Đổi thứ tự trong cùng cột, chỉ ghi `position` | [actually-output](features/actually-output.md) |
| `task.move` | | `id`, `quadrant`, `due_at?`, `after_id?` | `Task` | Chuyển ô / đổi thứ tự / đặt hạn | [actually-output](features/actually-output.md) |
| `task.keepInBoard` | | `id`, `after_id?` (vắng = cuối ô, null = đầu ô) | `Task` | Đưa việc vừa bị đẩy sang Deadline về lại ô cũ và giữ ở đó tới hạn. Không có trong MCP | [actually-output](features/actually-output.md) |
| `task.complete` | | `id` | `Task` | Đánh dấu xong | [actually-output](features/actually-output.md) |
| `task.restore` | | `id`, `quadrant?`, `due_at?` | `Task` | Đưa việc đã xong trở lại | [actually-output](features/actually-output.md) |
| `task.delete` | | `id` | `{}` | Xoá mềm | [actually-output](features/actually-output.md) |
| `task.openLink` | | `id` | `{}` | Mở `link` của việc bằng trình duyệt (chỉ http/https) | [actually-output](features/actually-output.md) |
| `penalty.serve` | | `id` | `Penalty` | Xác nhận đã chịu phạt | [penalties](features/penalties.md) |

## Pomodoro

| Lệnh | Kiểu | Input | Kết quả | Việc làm | File |
|---|---|---|---|---|---|
| `smallTask.list` | | — | `SmallTaskList` | Danh sách việc nhỏ hôm nay; đóng các ngày đã qua (có thể phát `day_changed`, `penalty_created`) | [pomodoro](features/pomodoro.md) |
| `smallTask.create` | | `title` | `SmallTaskList` | Thêm việc nhỏ | [pomodoro](features/pomodoro.md) |
| `smallTask.update` | | `id`, `patch: SmallTaskPatch` | `SmallTaskList` | Sửa tên, lặp hằng ngày, thưởng/phạt | [pomodoro](features/pomodoro.md) |
| `smallTask.setDone` | | `id`, `done` | `SmallTaskList` | Tích / bỏ tích hôm nay | [pomodoro](features/pomodoro.md) |
| `smallTask.undoLastTick` | | — | `SmallTaskList` | Hoàn tác lần tích gần nhất trong ngày | [pomodoro](features/pomodoro.md) |
| `smallTask.reorder` | | `id`, `after_id` (null = lên đầu) | `SmallTaskList` | Đổi thứ tự | [pomodoro](features/pomodoro.md) |
| `smallTask.delete` | | `id` | `SmallTaskList` | Xoá mềm | [pomodoro](features/pomodoro.md) |
| `timer.get` | | — | `Timer` | Trạng thái đồng hồ (đối chiếu giờ, có thể phát `timer_phase_ended`) | [pomodoro](features/pomodoro.md) |
| `timer.start` | | — | `Timer` | Bắt đầu / tiếp tục phần đang chọn; từ idle là pha làm | [pomodoro](features/pomodoro.md) |
| `timer.select` | | `part` (`prep` / `focus`) | `Timer` | Chọn đồng hồ Chuẩn bị hoặc Làm + Nghỉ; đổi thì bỏ pha dở, không tính phiên | [pomodoro](features/pomodoro.md) |
| `timer.pause` | | — | `Timer` | Tạm dừng | [pomodoro](features/pomodoro.md) |
| `timer.resetPhase` | | — | `Timer` | Làm lại pha hiện tại | [pomodoro](features/pomodoro.md) |

## Thời khoá biểu

| Lệnh | Kiểu | Input | Kết quả | Việc làm | File |
|---|---|---|---|---|---|
| `timetable.import` | đ | `source` (đường dẫn file) | `TimetableImportResponse` | Đọc xlsx/csv/ics/pdf offline, tạo TKB chưa kích hoạt | [timetable](features/timetable.md) |
| `stash_dropped_file` | | thân lệnh là **bytes thô**, header `file-name` | `string` (đường dẫn) | Lưu file kéo thả vào cache (`dropped.<đuôi>`, tối đa 20 MB) để có đường dẫn cho lệnh nhập. Gọi bằng `api.stashDroppedFile` | [timetable](features/timetable.md) |
| `timetable.create` | | `name?` | `Timetable` | Tạo TKB trống | [timetable](features/timetable.md) |
| `timetable.list` | | — | `{ timetables: Timetable[] }` | Mọi TKB | [timetable](features/timetable.md) |
| `timetable.get` | | `id` | `TimetableGetResponse` `{ timetable, events, can_activate }` | Một TKB để sửa | [timetable](features/timetable.md) |
| `timetable.rename` | | `id`, `name` | `Timetable` | Đổi tên | [timetable](features/timetable.md) |
| `timetable.delete` | | `id` | `{}` | Xoá mềm (không xoá TKB đang dùng) | [timetable](features/timetable.md) |
| `timetable.activate` | | `id` | `TimetableActivateResponse` `{ timetable, placements }` | Dùng TKB này, xếp lại lộ trình | [timetable](features/timetable.md) |
| `timetable.week` | | — | `WeekViewResponse` | Tuần hiện tại của TKB đang dùng (sự kiện, đầu việc) | [timetable](features/timetable.md) |
| `event.save` | | `id?`, `timetable_id`, `category_id`, `weekday`, `start`, `end` (`"HH:MM"`), `note?` | `EventSaveResponse` `{ event, moved }` | Tạo/sửa sự kiện; có thể dời khối lộ trình | [timetable](features/timetable.md) |
| `event.delete` | | `id` | `{}` | Xoá mềm sự kiện | [timetable](features/timetable.md) |
| `category.list` | | — | `{ categories: Category[] }` | Đầu việc | [timetable](features/timetable.md) |
| `category.save` | | `id?`, `name`, `color` (1–9) | `Category` | Tạo/sửa đầu việc | [timetable](features/timetable.md) |
| `category.delete` | | `id` | `{}` | Xoá (bị từ chối khi đang dùng) | [timetable](features/timetable.md) |

## Đọc TKB bằng AI

| Lệnh | Kiểu | Input | Kết quả | Việc làm | File |
|---|---|---|---|---|---|
| `ai.status` | đ | — | `AiStatus` | Khoá API đã lưu chưa, nhà cung cấp, model, AI cài sẵn đã chọn, `agents_here` | [ai-reading](features/ai-reading.md) |
| `ai.save` | đ | `provider`, `region?`, `model?`, `api_key`, `pin` | `AiStatus` | Niêm phong và lưu khoá API | [ai-reading](features/ai-reading.md) |
| `ai.update` | đ | `model`, `region?` | `AiStatus` | Đổi model / vùng | [ai-reading](features/ai-reading.md) |
| `ai.test` | đ | `pin` | `{}` | Thử gọi AI bằng khoá đã lưu | [ai-reading](features/ai-reading.md) |
| `ai.forget` | đ | — | `AiStatus` | Xoá khoá API (mọi máy) | [ai-reading](features/ai-reading.md) |
| `ai.agents` | đ | — | `AiAgents` `{ supported_here, agents, chosen }` | Liệt kê AI cài sẵn đã biết; chạy thử từng chương trình tìm thấy để xem có đọc ảnh được không. Android: `supported_here: false` | [ai-reading](features/ai-reading.md) |
| `ai.chooseAgent` | đ | `id` (null = bỏ chọn) | `AiStatus` | Chọn AI cài sẵn (lưu `app_meta.ai_agent`) | [ai-reading](features/ai-reading.md) |
| `timetable.importAi` | đ | `source`, `pin` | `TimetableImportResponse` | Đọc ảnh/PDF scan bằng AI qua khoá API | [ai-reading](features/ai-reading.md) |
| `timetable.importAgent` | đ | `source` (chỉ ảnh .png/.jpg) | `TimetableImportResponse` | Đọc ảnh bằng AI cài sẵn đã chọn, không cần PIN (chỉ Windows) | [ai-reading](features/ai-reading.md) |

## Lộ trình và mục tiêu

| Lệnh | Kiểu | Input | Kết quả | Việc làm | File |
|---|---|---|---|---|---|
| `roadmap.list` | | — | `RoadmapListResponse` `{ items, figures }` | Việc dài hạn và số liệu thời gian | [roadmap](features/roadmap.md) |
| `roadmap.save` | | `id?`, `title`, `priority`, `session_minutes` | `RoadmapSaveResponse` `{ item, placement }` | Tạo/sửa và xếp buổi | [roadmap](features/roadmap.md) |
| `roadmap.delete` | | `id` | `{}` | Xoá mềm, gỡ các buổi đã xếp | [roadmap](features/roadmap.md) |
| `roadmap.place` | | `id` | `Placement` | Xếp lại các buổi còn thiếu | [roadmap](features/roadmap.md) |
| `goal.tree` | | — | `{ goals: Goal[] }` | Toàn bộ cây | [goals](features/goals.md) |
| `goal.save` | | `id?`, `level`, `parent_id` (null cho `year`), `title` | `Goal` | Tạo/sửa mục tiêu | [goals](features/goals.md) |
| `goal.setAchieved` | | `id`, `achieved` | `Goal` | Đánh dấu đạt / bỏ đạt | [goals](features/goals.md) |
| `goal.delete` | | `id`, `confirmed_count` | `{ deleted: number }` | Xoá cả nhánh; `confirmed_count` phải khớp số mục sẽ xoá | [goals](features/goals.md) |
| `goal.toTask` | | `id` | `Task` | Tạo việc Actually Output từ mục tiêu | [goals](features/goals.md) |

## Nhật ký

| Lệnh | Kiểu | Input | Kết quả | Việc làm | File |
|---|---|---|---|---|---|
| `diary.status` | đ | — | `DiaryStatus` | Đã có PIN chưa, đang mở hay khoá, chờ thử lại | [diary](features/diary.md) |
| `diary.setup` | đ | `pin` | `{ recovery_code }` | Tạo PIN lần đầu, trả mã khôi phục (hiện một lần) | [diary](features/diary.md) |
| `diary.unlock` | đ | `pin` | `{ today }` | Mở nhật ký | [diary](features/diary.md) |
| `diary.lock` | đ | — | `{}` | Khoá (lý do `user`) | [diary](features/diary.md) |
| `diary.changePin` | đ | `current_pin`, `new_pin` | `{}` | Đổi PIN | [diary](features/diary.md) |
| `diary.newRecoveryCode` | đ | `pin` | `{ recovery_code }` | Tạo mã khôi phục mới | [diary](features/diary.md) |
| `diary.recover` | đ | `code`, `new_pin` | `{ today }` | Mở bằng mã khôi phục, đặt PIN mới | [diary](features/diary.md) |
| `diary.erase` | đ | `phrase`, `new_pin` | `{ recovery_code }` | Xoá sạch nhật ký, tạo khoá mới | [diary](features/diary.md) |
| `diary.list` | đ | `cursor?` | `DiaryListResponse` `{ lines, next }` | Danh sách ngày có trang | [diary](features/diary.md) |
| `diary.get` | đ | `date` | `DiaryPage` `{ date, text, saved_at }` | Đọc trang một ngày | [diary](features/diary.md) |
| `diary.save` | đ | `date`, `text` | `{ saved_at }` | Lưu trang | [diary](features/diary.md) |
| `diary.unify` | đ | `own_pin`, `other_pin` | `{}` | Gộp hai khoá nhật ký sau khi ghép máy | [diary](features/diary.md) |

## Ghép máy và đồng bộ

| Lệnh | Kiểu | Input | Kết quả | Việc làm | File |
|---|---|---|---|---|---|
| `sync.status` | | — | `SyncStatus` | Trạng thái sync, tên máy này, danh sách máy | [sync-pairing](features/sync-pairing.md) |
| `note.list` | đ | — | `{ notes: NoteItem[] }` | Danh sách ghi chú, mới sửa trước | [notes](features/notes.md) |
| `note.get` | đ | `id` | `Note` | Đọc một ghi chú | [notes](features/notes.md) |
| `note.create` | đ | `title`, `body` | `Note` | Tạo ghi chú | [notes](features/notes.md) |
| `note.save` | đ | `id`, `title`, `body`, `version` | `{ note, kept_other_copy }` | Lưu; `version` cũ thì giữ cả hai bản | [notes](features/notes.md) |
| `note.setColor` | đ | `id`, `color` (`null` là mặc định) | `Note` | Đổi màu hoặc chủ đề, không tính là sửa chữ | [notes](features/notes.md) |
| `note.delete` | đ | `id` | `{}` | Xoá trên mọi máy | [notes](features/notes.md) |
| `note.imageAdd` | | `data` (base64) | `{ name }` | Cất một ảnh | [notes](features/notes.md) |
| `note.imageGet` | đ | `id` | `{ mime, data }` | Đọc một ảnh | [notes](features/notes.md) |
| `note.imageSave` | | `id` | `{ file_name, place }` | Lưu ảnh ra Downloads / Thư viện ảnh | [notes](features/notes.md) |
| `note.imageCopy` | | `id` | `{}` | Đưa ảnh vào clipboard (Android) | [notes](features/notes.md) |
| `note.imagePasted` | đ | — | `{ data }` | Ảnh trong clipboard (Android) | [notes](features/notes.md) |
| `note.pin` | | `id` | `{ added }` | Desktop mở cửa sổ ghi chú nổi; Android xin thêm widget | [notes](features/notes.md) |
| `note.unpin` | | `id` | `{}` | Đóng cửa sổ ghi chú nổi (desktop) | [notes](features/notes.md) |
| `note.setOnTop` | | `id`, `on_top` | `{}` | Ghim cửa sổ nổi lên trên cửa sổ khác (desktop) | [notes](features/notes.md) |
| `note.widgetTarget` | | — | `{ target: { id } \| null }` | Ghi chú mà widget vừa yêu cầu mở, đọc một lần; `id: null` là trang mới (Android) | [notes](features/notes.md) |
| `note.showKeyboard` | | — | `{}` | Mở bàn phím cho trang mới tạo từ widget (Android) | [notes](features/notes.md) |
| `note.folder` | đ | — | `NoteFolderStatus` `{ path, problem, skipped, missing }` | Thư mục lưu ghi chú và tình trạng (desktop) | [notes](features/notes.md) |
| `note.folderCheck` | đ | `path` | `{ files }` | Đếm file `.md` trước khi chọn thư mục (desktop) | [notes](features/notes.md) |
| `note.folderSet` | | `path` (`null` là thôi) | `NoteFolderStatus` | Chọn, đổi hoặc bỏ thư mục lưu (desktop) | [notes](features/notes.md) |
| `note.folderMissing` | | `ids`, `delete` | `NoteFolderStatus` | Trả lời cho các file đã mất: xoá ghi chú hay ghi lại file (desktop) | [notes](features/notes.md) |
| `sync.now` | đ | — | `SyncStatus` | Bỏ kết nối cũ, tìm và nối lại, chờ tối đa 8 giây | [sync-pairing](features/sync-pairing.md) |
| `sync.log` | | — | `{ entries: SyncLogEntry[] }` | Nhật ký đồng bộ, mới nhất trước | [sync-pairing](features/sync-pairing.md) |
| `sync.allowNetwork` | đ | — | `{ allowed }` | Hỏi quyền mạng nội bộ (Android 17+). Windows: luôn `true` | [sync-pairing](features/sync-pairing.md) |
| `device.rename` | | `name` | `SyncStatus` | Đổi tên máy này | [sync-pairing](features/sync-pairing.md) |
| `pair.offer` | đ | — | `PairOffer` | Mở cổng, hiện mã QR | [sync-pairing](features/sync-pairing.md) |
| `pair.stopOffer` | đ | — | `{}` | Ngừng mời ghép | [sync-pairing](features/sync-pairing.md) |
| `pair.accept` | đ | `qr` (chuỗi đọc từ mã) | `PairResult` | Ghép với máy đang hiện QR | [sync-pairing](features/sync-pairing.md) |
| `pair.resolveDiary` | đ | `pairing_id`, `own_pin`, `other_pin` | `Device` | Hoàn tất ghép khi hai máy đều có nhật ký | [sync-pairing](features/sync-pairing.md) |
| `pair.cancel` | đ | `pairing_id` | `{}` | Huỷ lượt ghép dở | [sync-pairing](features/sync-pairing.md) |
| `pair.revoke` | đ | `device_id` | `{}` | Bỏ ghép một máy | [sync-pairing](features/sync-pairing.md) |

## Sao lưu

| Lệnh | Kiểu | Input | Kết quả | Việc làm | File |
|---|---|---|---|---|---|
| `backup.export` | đ | `password` (8–200 ký tự) | `{ warning: "none" \| "no_recovery_code", file_name }` | Ghi file sao lưu mã hoá vào Downloads | [backup](features/backup.md) |
| `backup.inspect` | đ | `source` (đường dẫn hoặc `content://`), `password` | `BackupSummary` | Mở thử, đếm nội dung | [backup](features/backup.md) |
| `backup.restore` | đ | `source`, `password`, `recovery_code?` | `BackupSummary` | Gộp dữ liệu từ file | [backup](features/backup.md) |
| `copies.offer` | | — | `DataCopy` hoặc `null` | Bản sao nên hỏi khôi phục, chỉ khi app đang trống | [data-copies](features/data-copies.md) |
| `copies.restore` | | `name` | — | Đưa bản sao vào thay rồi mở lại app | [data-copies](features/data-copies.md) |

## Cài đặt và hệ thống

| Lệnh | Kiểu | Input | Kết quả | Việc làm | File |
|---|---|---|---|---|---|
| `app.state` | | — | `AppState` `{ today, weekday, iso_week, platform }` | Ngày hôm nay, nền tảng (`windows`/`android`) | [settings](features/settings.md) |
| `settings.get` | | — | `Settings` | Đọc cài đặt | [settings](features/settings.md) |
| `settings.update` | | `patch: SettingsPatch` | `Settings` | Sửa cài đặt | [settings](features/settings.md) |
| `system.openSettings` | | `kind` | `{}` | Mở Cài đặt Windows: `notifications`, `camera`, `battery`. Android luôn `UNSUPPORTED` | [settings](features/settings.md) |

## Điện thoại, cập nhật, báo cáo lỗi

| Lệnh | Kiểu | Input | Kết quả | Việc làm | File |
|---|---|---|---|---|---|
| `backgroundSync.status` | | — | `BackgroundSyncStatus` `{ available, enabled }` | Công tắc đồng bộ nền. Windows: `available: false` | [mobile-android](features/mobile-android.md) |
| `backgroundSync.set` | | `enabled` | `BackgroundSyncStatus` | Bật/tắt `SyncService`. Windows: không làm gì | [mobile-android](features/mobile-android.md) |
| `background.status` | | — | `BackgroundStatus` `{ available, enabled, notifications_blocked }` | Công tắc chạy ngầm và tự mở cùng Windows (Android: `available: false`); hệ thống có đang chặn thông báo không | [reminders](features/reminders.md) |
| `background.set` | | `enabled` | `BackgroundStatus` | Windows: ghi/xoá mục tự mở trong registry và lưu công tắc. Android: không làm gì | [reminders](features/reminders.md) |
| `update.status` | | — | `UpdateStatus` `{ available, enabled, version, can_check, ready_version }` | Trạng thái tự cập nhật | [update-errlog](features/update-errlog.md) |
| `update.set` | | `enabled` | `UpdateStatus` | Bật/tắt tự cập nhật (Android xin quyền cài APK) | [update-errlog](features/update-errlog.md) |
| `update.check` | | — | `UpdateStatus` | Windows: kiểm và tải bản mới ngay | [update-errlog](features/update-errlog.md) |
| `update.install` | | — | — | Windows: sao dữ liệu, chạy bộ cài, thoát app. Android: `UNSUPPORTED` | [update-errlog](features/update-errlog.md) |
| `errors.record` | | `source` (`command`/`ui`), `command?`, `code?`, `reason?`, `location?` | `{}` | Ghi một dòng nhật ký lỗi; trường sai mẫu bị bỏ, trường lạ làm từ chối cả bản ghi | [update-errlog](features/update-errlog.md) |
| `errors.export` | | `destination` (đường dẫn hoặc URI `content://`) | `{}` | Ghi báo cáo lỗi dạng chữ | [update-errlog](features/update-errlog.md) |

## App AI (MCP)

Chỉ trang gọi được; không có tool MCP nào tới các lệnh này (BR-MCP-09).

| Lệnh | Kiểu | Input | Kết quả | Việc làm | File |
|---|---|---|---|---|---|
| `aiUndo.list` | | — | `{ undos: AiUndo[] }` | Thay đổi TKB của app AI còn hoàn lại được | [mcp](features/mcp.md) |
| `aiUndo.restore` | | `id` | `AiUndoResult` `{ skipped_events, kept_categories }` | Đưa TKB về như trước thay đổi đó, xoá bản chụp | [mcp](features/mcp.md) |

## Giao diện của riêng bạn

`device` là `laptop` hoặc `phone`. `Look` = `{ theme, tokens }` (giao diện đã kiểm tra và biến CSS core tính ra). `ThemeState` = `{ look | null, versions }`.

| Command | Input | Trả về | Việc | Chi tiết |
|---|---|---|---|---|
| `theme.get` | `device` | `ThemeState` | Giao diện đang dùng và các phiên bản | [theme](features/theme.md) |
| `theme.presets` | `device` | `{ looks }` | Giao diện mẫu | [theme](features/theme.md) |
| `theme.check` | `device`, `theme` | `Look` | Kiểm tra và chỉnh tương phản, không lưu. Lỗi `invalid_theme` | [theme](features/theme.md) |
| `theme.apply` | `devices[]`, `theme` | `{}` | Lưu làm giao diện đang dùng, thêm phiên bản | [theme](features/theme.md) |
| `theme.reset` | `device` | `ThemeState` | Về mặc định | [theme](features/theme.md) |
| `theme.restore` | `id` | `{}` | Dùng lại một phiên bản | [theme](features/theme.md) |
| `theme.design` | `device`, `wish`, `images[]`, `current?`, `pin?` | `Look` | Nhờ AI thiết kế, không lưu. Có `pin` thì dùng khoá API, không có thì dùng AI trên máy | [theme](features/theme.md) |
| `theme.import` | `device`, `file` (nội dung) | `Look` | Đọc file chia sẻ, lưu ảnh kèm theo, không áp dụng | [theme](features/theme.md) |
| `theme.export` | `device`, `destination` | `{}` | Ghi file chia sẻ (đường dẫn hoặc `content://`) | [theme](features/theme.md) |
| `theme.images` | — | `{ images }` | Ảnh đã lưu | [theme](features/theme.md) |
| `theme.imageData` | `id` | `{ url }` | Ảnh dạng data URL | [theme](features/theme.md) |
| `theme.imageAdd` | `name`, `data` (base64) | `ThemeImage` | Kiểm tra, nén, bỏ EXIF, lưu | [theme](features/theme.md) |
| `theme.imageDelete` | `id` | `{}` | Xoá ảnh | [theme](features/theme.md) |

## Theo nền tảng

| Lệnh | Windows | Android |
|---|---|---|
| `backgroundSync.*` | Trả `available: false`, không làm gì | Hoạt động |
| `background.*` | Hoạt động | Trả `available: false`, không làm gì |
| `update.*` | Tải sẵn, cài khi người dùng bấm | Tự cài; `update.check` không làm gì, `update.install` `UNSUPPORTED` |
| `copies.*` | Hoạt động | `copies.offer` luôn `null`; `copies.restore` `UNSUPPORTED` |
| `ai.agents`, `ai.chooseAgent`, `timetable.importAgent` | Hoạt động | Không có AI cài sẵn: `supported_here: false`; chọn/chạy thì `UNSUPPORTED` `agents_unavailable` |
| `system.openSettings` | 3 loại | Luôn `UNSUPPORTED` |
| `timetable.import` PDF | Dùng `pdfium.dll` đi kèm | Không đóng gói pdfium (`tauri.android.conf.json` đặt `resources: []`), đọc PDF lỗi `UNSUPPORTED` `reading_library_missing` |
| `errors.export` | Đường dẫn file | Thêm URI `content://` từ hộp thoại lưu |

Ngoài command của app, UI còn gọi plugin Tauri: `dialog` (`open`, `save` qua `api.pickFile`,
`api.pickSaveFile`), `notification`, và trên Android `barcode-scanner` (quét QR ghép máy).

## Lớp bọc `ui/src/lib/api.ts`

- `api.<tênLệnh>(...)` cho từng lệnh trên, có kiểu TS cho input và kết quả.
- `call(cmd, input)` → `invoke(cmd.replace('.', '_'), { input })`. Lỗi: ghi nhật ký qua
  `errors_record` (không chờ, không làm hỏng lỗi gốc) rồi ném tiếp.
- `setApiTransport(fn)` thay toàn bộ đường gọi — test UI dùng `fakeCore` trong
  [`ui/src/tests/fakeCore.ts`](../../ui/src/tests/fakeCore.ts). Khi có transport giả, `onEvent` không
  nghe gì và lỗi UI không được ghi.
- Tiện ích: `isAppError`, `errorMessage` (câu để hiện), `recordUiError`, `scriptLocation`,
  `stackLocation`, `stashDroppedFile`, `pickFile`, `pickSaveFile`, `onEvent`.

## Sự kiện gửi lên UI

| Sự kiện | Payload | Phát khi | Ai nghe |
|---|---|---|---|
| `data_changed` | `{ areas: string[] }` — `tasks`, `pomodoro`, `timer`, `timetable`, `roadmap`, `goals`, `settings`, `sync`, `diary`, `notes`, `penalties` | Sau mọi lệnh ghi, sau scheduler nếu có thay đổi, sau gộp sync/backup | Gần như mọi trang; widget Android |
| `penalty_created` | `{ penalties: Penalty[] }` | Luật tạo phạt mới (`task.list`, `task.update/move/restore`, scheduler) | Trang Actually Output, màn Hôm nay (mobile) |
| `timer_phase_ended` | `{ phase, timer: Timer }` | Một pha đồng hồ hết (scheduler hoặc `timer.get`) | Vỏ desktop, Pomodoro; widget Android |
| `day_changed` | `{ today: "YYYY-MM-DD" }` | Đóng sổ ngày cũ (scheduler, `smallTask.list`) | Vỏ desktop, TKB, Lịch (mobile); widget Android |
| `diary_locked` | `{ reason: "user" \| "background" \| "keys_changed" }` | Nhật ký đang mở bị khoá | Trang Nhật ký |
| `note_open` | `null` | App Android trở lại phía trước; UI hỏi `note.widgetTarget` | Vỏ mobile |
| `note_window_close` | `{ id }` | Windows yêu cầu đóng một cửa sổ ghi chú nổi | Cửa sổ ghi chú nổi |
| `note_folder_changed` | `NoteFolderStatus` | Tình trạng thư mục lưu ghi chú đổi (Windows) | Trang Ghi chú, vỏ desktop (hỏi khi mất file) |
| `sync_status_changed` | `{ status: SyncStatus }` | Trạng thái sync đổi | Vỏ desktop (chip đồng bộ), Cài đặt |
| `update_ready` | `{ version }` | Đã tải xong bản mới, hoặc vừa tắt tự cập nhật (`version: null`) (Windows) | Vỏ desktop, Cài đặt |
| `ai_activity` | `{ client, tool, ok }` | App AI vừa gọi một tool ghi/xoá/hộp thoại qua MCP (Windows) | Vỏ desktop (toast) |
| `ai_dialog_request` | `{ dialog: "backup_export" \| "backup_restore" \| "error_report" \| "timetable_import", client }` | Tool `ask_user_to_*` (Windows), sau khi đưa cửa sổ lên trước | Vỏ desktop → Cài đặt / Thời khoá biểu |
| `ai_app_linked` | `{ linked, restart }` (danh sách tên app) | App vừa tự kết nối với app AI ([mcp](features/mcp.md) BR-MCP-11) | `App.svelte` (toast) |

## Ghi chú lệch spec gốc

- Thêm lệnh không có trong `webNOcode_for_SM/WebNOcode_DesignSystem.commands.json`: `stash_dropped_file`,
  `ai.*`, `timetable.importAi`, `timetable.importAgent`, `update.*`, `backgroundSync.*`, `background.*`,
  `errors.record`, `errors.export`.
- Lệnh `update.*`, `backgroundSync.*`, `background.*`, `errors.*` và `stash_dropped_file` không đi qua
  `dispatch_json` nên test hợp đồng không gọi được qua đó.
- Lỗi giải mã input của lệnh trực tiếp là chuỗi của Tauri, không phải `AppError` như quy ước
  "Error shape `{code, message, details}` everywhere".
