---
summary: Triết lý sản phẩm và UX của Self Manager, mỗi nguyên tắc kèm hệ quả cụ thể khi làm tính năng mới.
code: [webNOcode_for_SM/WebNOcode_ideas.md, webNOcode_for_SM/WebNOcode_FE/base.css, ui/src/base.css, ui/src/App.svelte, ui/src/mobile/MobileApp.svelte, ui/src/components/AiSettings.svelte, ui/src/components/UpdateSettings.svelte]
related: [colors.md, components.md, layout-motion.md, accessibility.md, new-feature-checklist.md, ../spec/overview.md]
---
# Nguyên tắc thiết kế

Bộ `docs/design/` giữ cho app **trông và cư xử giống nhau** khi thêm tính năng mới. File này nói
*vì sao*; các file khác nói *làm thế nào*:

| File | Nội dung |
|---|---|
| [colors.md](colors.md) | Token màu, nghĩa, chỗ dùng, quy tắc |
| [shape-type-spacing.md](shape-type-spacing.md) | Font, cỡ chữ, khoảng cách, bo góc, bóng, z-index, breakpoint |
| [components.md](components.md) | Class và component dùng lại được |
| [layout-motion.md](layout-motion.md) | Bố cục desktop/điện thoại, kéo thả, chuyển động |
| [accessibility.md](accessibility.md) | Nhãn, focus, bàn phím, `data-id` |
| [new-feature-checklist.md](new-feature-checklist.md) | Checklist trước khi ship |

Mọi file mô tả code **bản 0.3.0**. Code là sự thật: thấy lệch thì sửa doc theo code (hoặc sửa
code rồi cập nhật doc cùng commit), giống quy ước ở [overview.md](../spec/overview.md).

## 1. Dữ liệu ở trên máy người dùng (local-first)

**Nghĩa là:** không tài khoản, không server, không cloud, không analytics, không gửi crash tự động.
Dữ liệu chỉ nằm trong SQLite trên máy và các máy đã ghép.

**Mạng chỉ được dùng cho đúng 3 việc**, cả 3 đều do người dùng chủ động:
- Đồng bộ LAN giữa các máy đã ghép bằng QR.
- Tự cập nhật (chỉ Android, công tắc "Tự cập nhật phiên bản mới" mặc định **tắt**).
- Gọi AI đọc ảnh thời khoá biểu khi người dùng đã nhập khoá API hoặc chọn AI cài trên máy.

**Hệ quả khi làm tính năng mới:**
- Không thêm request mạng nào ngoài 3 việc trên. Cần mạng thì phải là tuỳ chọn bật, mặc định tắt,
  có giải thích rõ trong `.dong-cai-dat`.
- Không tải font, icon, ảnh từ CDN. Font đã được bundle (xem [shape-type-spacing.md](shape-type-spacing.md)).
- Báo lỗi theo kiểu "Xuất báo cáo lỗi" ra file, người dùng tự gửi. Không upload ngầm.
- Chuỗi chào mừng nói thẳng điều này: "Mọi dữ liệu đều nằm trên máy của bạn, không cần tài khoản."

## 2. Một người dùng, mỗi bản cài độc lập

**Nghĩa là:** không vai trò, không chia sẻ, không workspace. Chủ sở hữu sẽ tặng app cho người khác
"như WinRAR": cài, dùng, tự giữ dữ liệu.

**Hệ quả:**
- Không hardcode gì riêng cho chủ app (tên, đường dẫn, khoá). Tên hiển thị lấy từ `owner_name`.
- Không cần màn hình đăng nhập, phân quyền, danh sách người dùng.
- Dữ liệu mẫu chỉ có trong mockup; app thật bắt đầu rỗng. Màn rỗng phải có câu hướng dẫn
  (ví dụ "Ô này trống. Thêm việc ở Nhập nhanh nhé.").

## 3. Kỷ luật bằng đầu ra kiểm chứng được và thưởng – phạt

**Nghĩa là:** app không chỉ ghi việc, nó ép người dùng làm thật. Việc phải có **đầu ra kiểm chứng
được** ("Chỉ ghi việc có đầu ra kiểm chứng được."), có hạn chót, và có thưởng/phạt tự đặt.

**Hệ quả:**
- Tính năng mới gắn với việc làm thì cân nhắc có `reward` / `penalty` dạng chữ tự do, như việc
  Actually Output và việc nhỏ Pomodoro.
- Phạt phải **hiện rõ, khó lờ đi**: dải `.dai-phat` màu đỏ trên đầu trang, hộp thoại "Đã chịu phạt".
  Thưởng thì vui: dải `.dai-thuong` vàng chanh, toast "🎁 Thưởng: …".
- App không tự tick hộ người dùng (không tự đánh dấu xong việc nhỏ hay mục tiêu).
- Lưu lịch sử (phiên tập trung, hoàn thành, sự kiện phạt) từ đầu, vì sẽ có thống kê sau. Nhưng
  **không hiện placeholder** cho tính năng chưa làm.

## 4. Ít chạm, nhanh

**Nghĩa là:** thêm việc chỉ cần gõ tên + Enter ("Nhập nhanh"); xếp vào ô bằng kéo thả hoặc một chạm.
Chỉ hỏi thêm khi bắt buộc (ô Quan trọng / Không quan trọng lắm mới hỏi hạn chót).

**Hệ quả:**
- Form mới: chỉ trường bắt buộc nằm ở bước đầu; trường phụ để trong hộp thoại chi tiết.
- Enter trong ô nhập là lưu (đa số `o-dien` đã có `onkeydown` Enter).
- Lưu tự động khi có thể (nhật ký autosave, tên chủ lưu `onblur`); không bắt bấm "Lưu" thừa.
- Điện thoại: nút và vùng chạm tối thiểu 44px.

## 5. Chạy offline, nhanh, bền

**Hệ quả:**
- Mọi màn phải dùng được không mạng. Tính năng cần mạng phải nói rõ khi thiếu mạng.
- Không có spinner toàn màn hình; lỗi hiện qua toast `.thong-bao-nho` hoặc dòng lỗi trong hộp thoại.
- Thao tác phá huỷ (xoá, gỡ máy, bỏ thay đổi) luôn qua `ConfirmDialog` (`askConfirm`).

## 6. Riêng tư: nhật ký là vùng cấm

**Nghĩa là:** nhật ký khoá bằng PIN 6 số, mã hoá trên đĩa, tự khoá khi rời trang hoặc app ở nền
khoảng 1 phút. Khoá API AI có PIN AI riêng, không nằm trong file sao lưu.

**Hệ quả:**
- **AI là opt-in và không bao giờ đọc nhật ký.** Hiện AI chỉ đọc ảnh thời khoá biểu. Tính năng AI
  mới phải được người dùng bật, và không được đưa nội dung nhật ký vào prompt.
- Không log nội dung nhật ký, PIN, khoá API ra báo cáo lỗi.
- Bí mật (khoá, PIN) không hiện lại đầy đủ: chỉ 4 ký tự cuối ("Khóa: ••••abcd").

## 7. Giao diện tiếng Việt, gần gũi

**Nghĩa là:** toàn bộ chữ trên UI là tiếng Việt có dấu; code, tên biến, commit là tiếng Anh.
Tên class CSS và `data-id` cũng là tiếng Việt không dấu (`nut-phu`, `o-bat-len`, `menu-lo-trinh`).

**Ghi chú ngắn về chữ trên UI** (không có file riêng):
- Giọng thân mật, ngắn, xưng "bạn": "Ô này trống. Thêm việc ở Nhập nhanh nhé."
- Nút là động từ ngắn: "Lưu", "Hủy", "Xóa", "Bỏ qua", "Bắt đầu", "Để sau".
- Toast xác nhận kết quả: "Đã thêm vào chờ xếp", "Đã xóa việc", "Đã lưu model".
- Lỗi nói cách sửa: "Hạn chót phải ở tương lai", "Hãy nhập tên việc".
- Tiêu đề xác nhận là câu hỏi: "Bỏ thay đổi?", "Xóa khóa API?".
- Giữ nguyên tên riêng tiếng Anh đã quen: "Actually Output", "Pomodoro", "Deadline".

## 8. Mockup là nguồn sự thật về hình thức

**Nghĩa là:** chủ app gắn bó với thiết kế trong `webNOcode_for_SM/WebNOcode_FE/`. Spec gốc ghi: *reuse its HTML
structure and `base.css` as is; do not redesign*. [`ui/src/base.css`](../../ui/src/base.css) gần như
chép nguyên [`webNOcode_for_SM/WebNOcode_FE/base.css`](../../webNOcode_for_SM/WebNOcode_FE/base.css) (chỉ khác logo ảnh và mục Cài đặt
cuối menu thay cho khối chân menu).

**Hệ quả:**
- **Không redesign, không thêm CSS framework / UI kit.** Màn mới ghép từ class sẵn có
  (`o-bat-len`, `the`, `nut`, `nut-phu`, `o-dien`, `dong-cai-dat`…), xem [components.md](components.md).
- Cần style mới thì dùng token sẵn có (xem [colors.md](colors.md)), đặt tên class tiếng Việt cùng kiểu.
- Phong cách nhận diện: nền kem ấm, viền 1.5px, xanh ngọc `--chinh` cho hành động chính, vàng chanh
  `--nhan` cho điểm nhấn/đang chọn, **bóng cứng lệch** (offset shadow) màu chữ cho thứ cần nổi bật.
  Đừng đổi sang bóng mờ kiểu Material hay gradient.
- Vỏ điện thoại (`.dt-app`) là phần vẽ thêm sau mockup nhưng dùng cùng bảng màu và tinh thần.

## 9. Trạng thái không bao giờ chỉ bằng màu

**Nghĩa là:** mọi trạng thái có thêm chữ hoặc ký hiệu: quá hạn có chip "Quá hạn", đồng bộ có chữ
"Đã đồng bộ", ô ma trận có tên, xong có ✓ và gạch ngang. Chi tiết ở [accessibility.md](accessibility.md).

## 10. Một app, hai vỏ

**Nghĩa là:** cùng UI Svelte chạy trên Windows (vỏ desktop, menu trái) và Android (vỏ điện thoại,
tab dưới, bottom sheet). Vỏ được chọn theo nền tảng, không theo độ rộng cửa sổ.
Chi tiết ở [layout-motion.md](layout-motion.md).

**Hệ quả:** tính năng mới phải chạy được trên cả hai vỏ, có cách thay thế kéo thả bằng chạm và
bàn phím.
