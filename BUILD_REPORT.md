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

- **Bản Android phát hành.** Đã có bản debug (xem "Bản Android" bên dưới). Chưa có khóa ký bản phát hành, chưa nhập PDF trên điện thoại (cần kèm pdfium cho Android), chưa thử đồng bộ điện thoại với laptop qua Wi-Fi thật.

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
- **Đọc ảnh bằng AI thay cho OCR offline** (theo yêu cầu chủ dự án ngày 18/12/2026): ảnh chụp thời khóa biểu được gửi tới AI do chủ máy chọn (Claude, OpenAI, Gemini, DeepSeek, GLM, Qwen hoặc Groq), kết quả về bước 2 để rà soát. Tesseract và dữ liệu tiếng Việt (~19 MB) được gỡ khỏi bản cài. File .xlsx/.csv/.ics/.pdf vẫn đọc offline; PDF dạng ảnh scan báo dùng "Nhập từ ảnh (AI)". Trên điện thoại không hiện mục tải file. AC-28 phần ảnh đổi thành "ảnh offline được chỉ sang nhập bằng AI"; AC-29 kiểm qua đường AI.
- **Khóa API AI:** thêm các lệnh `ai.status`, `ai.save`, `ai.update`, `ai.test`, `ai.forget`, `timetable.importAi` (không có trong commands.json) và bảng `ai_key`, `ai_attempt` (migration `0002_ai.sql`). Khóa được mã hóa XChaCha20-Poly1305 bằng khóa dẫn từ Argon2id (64 MB, 3 vòng) trên mã PIN AI 6 số cộng bí mật thiết bị trong kho khóa của hệ điều hành; đồng bộ sang máy đã ghép như khóa nhật ký; không vào file sao lưu; giao diện chỉ thấy 4 ký tự cuối. Sai PIN 5 lần thì phải chờ, 10 lần thì khóa bị xóa trên mọi máy. Quên PIN thì xóa khóa và nhập lại. App chỉ gọi HTTPS tới địa chỉ cố định của từng nhà cung cấp, không theo chuyển hướng. Bộ kiểm thử bảo mật riêng cho phần này làm sau.
- **AI có sẵn trên máy (chỉ laptop):** thêm `ai.agents`, `ai.chooseAgent`, `timetable.importAgent` và trường `agents_here`, `agent`, `agent_name` trong `ai.status`. App tìm các chương trình AI đã cài sẵn theo danh sách cố định lấy từ ACP registry (Claude Code, Gemini CLI, Codex, Copilot CLI, Qwen Code, Kimi, OpenCode, Goose, Cursor Agent, Mistral Vibe); không tải hay cài gì, không đọc token của chương trình khác. Claude Code chạy chế độ headless với `--tools "" --restricted --strict-mcp-config --no-session-persistence` và app dừng nếu nó báo có công cụ; các chương trình khác nói chuyện qua ACP với `fs`/`terminal` tắt, mọi yêu cầu quyền bị từ chối, mọi lần gọi công cụ làm dừng lượt đọc. Mỗi lần chạy trong một thư mục tạm trống. Lựa chọn lưu trong `app_meta` (`ai_agent`), không đồng bộ vì mỗi máy cài khác nhau. `crates/app/tests/real_agent.rs` chỉ chạy khi đặt `SM_REAL_AGENT`.
- **Bản Android:** cùng lõi Rust, build bằng Tauri Android (`crates/app/gen/android`, gói `app.selfmanager.android`), không cần mở Android Studio: `scripts/android.ps1 build|install|attach`. Giao diện điện thoại riêng trong `ui/src/mobile/` theo mockup của chủ (thanh tab Hôm nay, Pomodoro, Lịch, Thêm), dữ liệu và luật lấy từ backend; bản desktop không đổi. Khóa bí mật (nhật ký, khóa API) lưu bằng `android-native-keyring-store`: file riêng của app, mã hóa bằng khóa trong Android Keystore. HTTPS kiểm tra chứng chỉ bằng danh sách gốc Mozilla gắn trong app. Tắt sao lưu và chuyển máy của Android cho dữ liệu app. Chuông Pomodoro là thông báo hẹn giờ chính xác (`USE_EXACT_ALARM`), vẫn kêu khi tắt màn hình. Quét QR ghép máy bằng plugin barcode-scanner, chỉ xin quyền camera khi bấm quét. Điện thoại không có mục "AI có sẵn trên máy" và chưa nhập được PDF.
- **Tự khóa nhật ký:** tính từ lúc cửa sổ mất focus 60 giây. Trang cũ đang sửa dở được lưu trước khi khóa.
- **Đồng bộ:** `device_id` là UUID thay vì hash của khóa; một lượt dữ liệu được ghi trọn trong một lần, đứt giữa chừng thì lần sau gửi lại; app không đợi 10 giây trước khi xét phạt lúc mở, phạt oan sẽ tự hủy sau khi đồng bộ.
- **Kéo thả file:** thêm lệnh nội bộ `stash_dropped_file`, không nằm trong danh sách lệnh của bản thiết kế.
- **Cài đặt** nằm ở đáy thanh bên, tách khỏi các trang làm việc, và khung trạng thái đồng bộ ở đáy thanh bên được bỏ vì thanh đầu đã có chip đồng bộ; trên điện thoại chip chỉ hiện chấm màu (theo yêu cầu chủ dự án ngày 18/12/2026). Bản mẫu để Cài đặt chung danh sách menu.
