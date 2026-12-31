---
summary: Bản sao dữ liệu tự động trên Windows ở ~/.self-manager/data (mỗi giờ, giữ 3 ngày), và tự hỏi khôi phục khi app trống mà còn bản sao.
code: [crates/core/src/copies.rs, crates/app/src/copies.rs, crates/app/src/lib.rs, ui/src/lib/dataCopies.ts, ui/src/App.svelte]
tables: [app_meta]
related: [backup.md, update-errlog.md, settings.md, sync-protocol.md, diary.md, ../data-model.md]
---
# Bản sao dữ liệu tự động

## Mục đích

Mất dữ liệu (gỡ app, xoá nhầm, file hỏng) thì lấy lại được mà người dùng không phải quản lý file nào. Khác với
[backup.md](backup.md): file `.smbackup` do người dùng tự lưu, có mật khẩu, để mang sang máy khác.

## Hành vi

- **Tự lưu.** Lúc mở app rồi mỗi giờ, app cập nhật bản sao của hôm nay.
- **App trống mà còn bản sao.** Trước hộp chào mừng, app hỏi "Tìm thấy dữ liệu cũ của bạn", kèm giờ lưu và số việc, lịch, trang
  nhật ký. "Khôi phục" → app tự mở lại với dữ liệu đó. "Hủy" → hộp chào mừng; lần mở sau app còn trống thì hỏi lại.
  Khôi phục lỗi → toast lý do rồi hộp chào mừng.
- **Người dùng mới** không có bản sao nào nên không bị hỏi. Cài đặt không có mục nào cho phần này (chủ dự án quyết định 25/12/2026).

## Quy tắc

- **BR-COPY-01 Chỗ lưu.** `C:\Users\<tên>\.self-manager\data\selfmanager-<YYYY-MM-DD>.db`: ngoài mọi thư mục trình gỡ app xoá.
  File là SQLite không mã hoá như file gốc; nhật ký bên trong vẫn mã hoá. Bản debug dùng `<thư mục test>/.self-manager/data`.
- **BR-COPY-02 Giữ 3 ngày gần nhất.** Database chưa có dữ liệu thì không chép.
- **BR-COPY-03 Bản trống không đẩy được bản đầy đủ.** Số dòng (tính cả dòng đã xoá mềm) tụt dưới một nửa so với một bản sao có từ
  10 dòng trở lên thì coi là đã mất dữ liệu: bản của hôm nay không bị ghi đè, và bản đầy đủ mới nhất được giữ thêm ngoài 3 ngày.
  Xoá tay trong app là xoá mềm nên không làm số dòng tụt.
- **BR-COPY-04 Trước khi nâng cấp.** Có migration mới thì lưu một bản trước khi chạy; lưu không được thì dừng, app không mở.
  Trước khi cài bản cập nhật, bản hôm nay cũng được làm mới. Android chỉ có phần trước migration, trong bộ nhớ riêng của app.
- **BR-COPY-05 Chỉ hỏi khi có thứ để khôi phục.** App không có dòng dữ liệu nào **và** có bản sao mở được, có dữ liệu. App đang có dữ
  liệu thì core từ chối khôi phục, nên không bao giờ đè lên dữ liệu đang có.
- **BR-COPY-06 Thay file an toàn.** Bản sao được mở thử, nâng cấp và `quick_check` ở `selfmanager.restore-part`, đổi tên thành
  `selfmanager.restore`, rồi app khởi động lại và thay file **trước khi** mở database. Bản hỏng hoặc tên lạ thì không đổi gì.
  Không thay được trong 5 giây thì bỏ, app chạy tiếp như trước.
- **BR-COPY-07 Đồng bộ sau khi khôi phục.** `change_counter` nhảy thêm 1.000.000 để thay đổi mới không trùng số máy đã ghép đã nhận.
  Thay đổi mới hơn trên máy đã ghép quay lại khi đồng bộ.
- **BR-COPY-08 Dọn cơ chế cũ (tới 0.4.3).** Bản sao ở `%LOCALAPPDATA%\Self Manager Backups` được chuyển sang chỗ mới;
  `selfmanager.bak-*` cạnh database bị xoá khi app đang có dữ liệu.

## Trạng thái & lỗi

Lỗi `CONFLICT` `app_not_empty`. Lỗi `IO`: `copy_failed`, `copy_missing`, `copy_restore_failed`,
`no_copies_dir`. Android gọi khôi phục: `UNSUPPORTED` `copies_unsupported`. Lỗi khi tự lưu im lặng, giờ sau thử lại.

## Commands

| Command | Input | Output |
|---|---|---|
| `copies.offer` | – | `{name, saved_at, tasks, events, diary_pages, notes}` hoặc `null`; Android luôn `null` |
| `copies.restore` | `{name}` | không trả về khi thành công (app mở lại) |

App AI (MCP) không có tool nào cho phần này.

## Kiểm thử

- [`crates/core/tests/copies.rs`](../../../crates/core/tests/copies.rs), [`dataCopies.test.ts`](../../../ui/src/tests/dataCopies.test.ts),
  và "offers lost data first" trong [`pages.test.ts`](../../../ui/src/tests/pages.test.ts).
- App thật: [verify data-copies.md](../../../.claude/skills/verify-self-manager/features/data-copies.md).
