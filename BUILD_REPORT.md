# Báo cáo bản dựng Windows

Ngày: 17/12/2026 · nhánh `build-windows`

## Mở app

- **Cài đặt:** chạy `target\Self Manager_0.1.0_x64-setup.exe`. File chưa có chữ ký số nên Windows SmartScreen có thể cảnh báo: bấm "More info" → "Run anyway".
- **Tự build lại:** trong thư mục gốc chạy `npm --prefix ui ci` rồi `npm --prefix ui run tauri -- build`. Bộ cài nằm ở `target\release\bundle\nsis\`.
- **Dữ liệu của bạn:** `%APPDATA%\app.selfmanager.desktop\selfmanager.db`. Khóa nhật ký và khóa đồng bộ nằm trong Windows Credential Manager.

## Đã làm được

| Phần | Nội dung |
|---|---|
| Actually Output | 4 ô, nhập nhanh, kéo thả, hạn chót, tự đẩy sang Deadline trước 3 ngày, thưởng/phạt, hoàn lại việc |
| Pomodoro | Đồng hồ, chuông, thông báo, việc nhỏ lặp hằng ngày; đóng cửa sổ khi đang chạy thì app ẩn xuống khay |
| Thời khóa biểu | Nhập từ xlsx, csv, ics, pdf, ảnh (đọc ngay trên máy, không cần mạng), kéo thả file, sửa tay, nhiều lịch |
| Lộ trình, Mục tiêu | Tự xếp buổi vào giờ trống; cây năm → 3 tháng → tuần, đẩy sang việc |
| Nhật ký | Mã hóa, PIN 6 số, mã khôi phục, tự khóa sau 60 giây rời app |
| Sao lưu | File mã hóa bằng mật khẩu, khôi phục và gộp dữ liệu |
| Đồng bộ 2 máy Windows | Ghép bằng QR, mã hóa, cùng Wi-Fi là tự chạy, gộp theo từng ô dữ liệu, gộp hai nhật ký |

## Chưa làm

- **Bản Android.** Máy build không có JDK, Android SDK/NDK và điện thoại thử. Đồng bộ hiện chỉ giữa các máy Windows.

## Chưa thử được

- Chưa chạy bộ cài: cài phần mềm lên máy nằm ngoài phạm vi được giao. Phần bấm thử dùng bản debug với cùng giao diện và tài nguyên.
- Chưa quét QR bằng webcam thật. Đã thử camera giả lập mở được, và đọc mã thật qua nút "Chọn ảnh mã QR".
- Đồng bộ mới thử bằng hai bản app chạy trên cùng một máy, chưa thử hai máy qua Wi-Fi. Lần đầu Windows Firewall có thể hỏi: chọn cho phép mạng Private.
- Chưa nghe chuông bằng tai. Đã kiểm tra hết phiên thì app tự chuyển sang nghỉ và cộng phiên.
- Mẫu thời khóa biểu dùng để test là dữ liệu tự tạo theo bố cục của trường. Ảnh thật bị mờ hoặc nghiêng có thể đọc sai, nên hãy rà ở bước 2.

## Kết quả test

```
cargo test --workspace        (chạy 3 lần liên tiếp, không lỗi)
  contracts      7 passed
  import_files   2 passed
  core (unit)   62 passed
  core_rules    27 passed
  diary_backup  11 passed
  import         2 passed
  sync          12 passed
npm run check   0 errors, 0 warnings
npm test        12 passed
```

Đã bấm thử trong app thật: cả 7 trang, nhập một file PDF, xuất bản sao lưu, tắt mở lại vẫn còn dữ liệu, ghép hai app bằng QR, đồng bộ hai chiều, tắt một bên rồi bắt kịp.

Test đã phát hiện và giúp sửa một lỗi thật: hai máy gọi nhau cùng lúc thì một kết nối bị cắt giữa lúc ghi, làm hình phạt oan không được hủy. Test `penalty_is_voided_when_a_connection_is_replaced` giữ lỗi này không quay lại.

## Chỗ làm khác tài liệu

- **Mã QR** chỉ hiện khi bấm "Hiện mã QR", không hiện sẵn, để app không mở cổng mạng khi chưa cần. Có thêm bản phóng to cho dễ quét.
- **Chọn ảnh mã QR:** thêm cho máy không có camera.
- **Đọc ảnh:** dùng dữ liệu `tessdata_best` thay vì `tessdata_fast` vì đọc dấu tiếng Việt đúng hơn; Tesseract chạy dạng DLL thay vì chương trình riêng; có danh sách từ để sửa dấu hay bị đọc sai.
- **Tự khóa nhật ký:** tính từ lúc cửa sổ mất focus 60 giây. Trang cũ đang sửa dở được lưu trước khi khóa.
- **Đồng bộ:** `device_id` là UUID thay vì hash của khóa; một lượt dữ liệu được ghi trọn trong một lần, đứt giữa chừng thì lần sau gửi lại; app không đợi 10 giây trước khi xét phạt lúc mở, phạt oan sẽ tự hủy sau khi đồng bộ.
- **Kéo thả file:** thêm lệnh nội bộ `stash_dropped_file`, không nằm trong danh sách lệnh của bản thiết kế.
- **Cài đặt** nằm ở đáy thanh bên, tách khỏi các trang làm việc, và khung trạng thái đồng bộ ở đáy thanh bên được bỏ vì thanh đầu đã có chip đồng bộ; trên điện thoại chip chỉ hiện chấm màu (theo yêu cầu chủ dự án ngày 18/12/2026). Bản mẫu để Cài đặt chung danh sách menu.
