---
summary: Checklist ngắn mà người hoặc AI phải đi qua trước khi ship một màn hình hay tính năng mới.
code: [ui/src/base.css, ui/src/mobile/mobile.css, ui/src/lib/api.ts, ui/src/lib/types.ts, ui/src/tests/fakeCore.ts, .claude/skills/verify-self-manager/features/README.md]
related: [principles.md, colors.md, shape-type-spacing.md, components.md, layout-motion.md, accessibility.md, ../spec/overview.md]
---
# Checklist cho tính năng mới

Đi lần lượt. Mục nào không áp dụng thì ghi lý do trong mô tả commit/PR, đừng bỏ qua im lặng.

## A. Trước khi code

- [ ] Đọc [principles.md](principles.md). Tính năng có cần mạng không? Có → phải là tuỳ chọn bật,
      mặc định tắt, nằm trong một `.dong-cai-dat` có giải thích. Không gửi gì ra ngoài ngầm.
- [ ] Có đụng tới nhật ký, PIN, khoá API không? Có → không log, không đưa vào AI, không hiện đầy đủ.
- [ ] Có mockup trong `webNOcode_for_SM/WebNOcode_FE/` cho màn này không? Có → chép đúng cấu trúc HTML và class.
      Không → ghép từ class sẵn có ([components.md](components.md)), không vẽ phong cách mới.
- [ ] Đã hỏi graphify (`graphify query "..."`) hoặc đọc spec tính năng gần nhất trong
      `docs/spec/features/` để dùng lại logic có sẵn.

## B. Giao diện

- [ ] **Chỉ dùng token** `var(--…)` cho màu, không hex/rgba mới ([colors.md](colors.md)). Bóng dùng
      `--bong` / `--bong-lon` hoặc bóng cứng lệch; bo góc, cỡ chữ, khoảng cách theo thang trong
      [shape-type-spacing.md](shape-type-spacing.md).
- [ ] Đọc được dưới [giao diện người dùng tự tạo](colors.md#11-css-phải-đổi-được-theo-giao-diện): thử mẫu "Hacker" và "Mộng mơ".
- [ ] **Dùng lại class**: `nut` / `nut-phu` / `nut-nho` / `nut-icon`, `the`, `o-dien`, `nhan-o`,
      `dong-cai-dat`, `chip-*`, `o-bat-len`. Tối đa một `.nut` chính mỗi vùng.
- [ ] Class mới: tên tiếng Việt không dấu; style cục bộ trong `<style>` của component; dùng ở ≥ 2 trang
      thì chuyển vào `base.css` / `mobile.css` và cập nhật [components.md](components.md).
- [ ] Không thêm thư viện UI, CSS framework, font hay icon từ CDN.
- [ ] Xoá / gỡ / bỏ thay đổi → `askConfirm`. Kết quả thao tác → `showToast`. Lỗi của trường → hiện
      trong hộp thoại/sheet.
- [ ] Màn rỗng có câu hướng dẫn thân thiện.

## C. Chữ trên UI

- [ ] Toàn bộ tiếng Việt có dấu, giọng thân mật, ngắn, xưng "bạn".
- [ ] Nút là động từ ngắn ("Lưu", "Hủy", "Xóa"); tiêu đề xác nhận là câu hỏi; lỗi nói cách sửa.
- [ ] Thuật ngữ đúng bảng thuật ngữ ở [overview.md](../spec/overview.md) ("Hạn chót", "Đầu việc", "Buổi"…).
- [ ] Code, tên biến, commit message: tiếng Anh.

## D. Hai vỏ

- [ ] Chạy được trên **vỏ desktop** (kể cả cửa sổ ≤ 900px) và **vỏ điện thoại**
      ([layout-motion.md](layout-motion.md)). Thử vỏ điện thoại trên Windows bằng
      `localStorage['sm-mobile']='1'` ở bản dev.
- [ ] Trang mới: thêm mục menu desktop `menu-<tên>`; trên điện thoại thêm tab (hiếm) hoặc mục trong
      `MORE_PAGES` (`di-<tên>`).
- [ ] Màn riêng điện thoại dùng `BottomSheet`, điều khiển ≥ 44px, tôn trọng `safe-area-inset`.
- [ ] Tuỳ chọn chỉ có trên một nền tảng thì ẩn hẳn trên nền tảng kia.

## E. Trợ năng

- [ ] Mọi ô nhập có `label for` hoặc `aria-label`; mọi nút chỉ-ký-hiệu có `aria-label` tiếng Việt.
- [ ] Hộp thoại có `role="dialog"`, `aria-modal`, `aria-labelledby`; đóng bằng ✕ và Escape.
- [ ] Trạng thái có chữ/ký hiệu đi kèm màu ([accessibility.md](accessibility.md) §6).
- [ ] Kéo thả (nếu có) có đường thay thế bằng nút, tới được bằng Tab và bằng chạm.
- [ ] Không `outline: none` mà không có dấu hiệu focus khác.
- [ ] Chuyển động mới dùng nhịp chung ([layout-motion.md](layout-motion.md) §6), ≤ 0.28s và tắt được bởi `prefers-reduced-motion`.

## F. `data-id`

- [ ] Gốc màn có `data-page` + `data-id="trang-<tên>"` + `data-feature`.
- [ ] Mọi nút, ô nhập, hộp thoại mà test/verify cần chạm tới đều có `data-id` theo mẫu ở
      [accessibility.md](accessibility.md) §7. Không đổi `data-id` đã phát hành.

## G. Code và dữ liệu

- [ ] Logic nghiệp vụ nằm ở core Rust (`crates/core`), UI chỉ gọi command qua
      [`ui/src/lib/api.ts`](../../ui/src/lib/api.ts) và kiểu trong
      [`ui/src/lib/types.ts`](../../ui/src/lib/types.ts).
- [ ] Bảng/cột mới: quyết định có sync và có vào bản sao lưu không; migration giữ dữ liệu cũ.
- [ ] Lỗi trả về dạng câu tiếng Việt hiển thị được (UI dùng `errorMessage(e)`).

## H. Kiểm thử

- [ ] Test core: `cargo test --workspace`.
- [ ] Test UI trong `ui/src/tests/` (Vitest + Testing Library), thêm command giả vào
      [`fakeCore.ts`](../../ui/src/tests/fakeCore.ts); tìm phần tử theo role + tên tiếng Việt hoặc `data-id`.
- [ ] `npm --prefix ui run check` và `npm --prefix ui test` xanh.
- [ ] Chứng minh trên app thật bằng skill `verify-self-manager` (desktop; Android qua
      `scripts/android.ps1` nếu tính năng có phần riêng điện thoại).

## I. Tài liệu

- [ ] Thêm/cập nhật spec tính năng `docs/spec/features/<tên>.md` theo khung ở
      [overview.md](../spec/overview.md): front-matter `summary`, `code`, `tables`, `related`; các H2
      `Mục đích`, `Hành vi`, `Quy tắc`, `Trạng thái & lỗi`, `Dữ liệu`, `Commands`, `Giao diện`,
      `Kiểm thử`, `Ghi chú`. Quy tắc nghiệp vụ mới có mã `BR-<TIỀN TỐ>-<số>`.
- [ ] Thêm/cập nhật recipe verify `.claude/skills/verify-self-manager/features/<tên>.md` với đúng các H2
      `Sub-features`, `How to get to it (user POV)`, `Driving it with playwright-cli`, `Gotchas`, và
      thêm một dòng vào bảng trong
      [`features/README.md`](../../.claude/skills/verify-self-manager/features/README.md).
- [ ] Có token/class/mẫu mới → cập nhật file tương ứng trong `docs/design/`.
- [ ] Thay đổi lớn → `graphify update .`.
- [ ] Không sửa `WebNOcode_*.md`, `WebNOcode_*.commands.json`, `WebNOcode_FE/` trong `webNOcode_for_SM/` (spec gốc cố định).
