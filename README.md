# Self Manager

**Giúp bản thân làm việc hiệu quả hơn.**

Self Manager là app quản lý bản thân, miễn phí, chạy trên **Windows** và **Android**.
Tài liệu này dành cho người dùng: cài app, dùng từng tính năng, ghép máy, sao lưu và xử lý sự cố.

## Mục lục

1. [Self Manager là gì](#1-self-manager-là-gì)
2. [Cài đặt](#2-cài-đặt)
3. [Dùng từng tính năng](#3-dùng-từng-tính-năng)
4. [Dùng trên điện thoại](#4-dùng-trên-điện-thoại)
5. [Ghép máy & đồng bộ](#5-ghép-máy--đồng-bộ)
6. [Sao lưu, cập nhật, báo lỗi](#6-sao-lưu-cập-nhật-báo-lỗi)
7. [Câu hỏi thường gặp](#7-câu-hỏi-thường-gặp)
8. [Dành cho lập trình viên](#8-dành-cho-lập-trình-viên)
9. [Giấy phép](#9-giấy-phép)

---

## 1. Self Manager là gì

Một app gom đủ thứ bạn cần để làm việc có kỷ luật:

| Tính năng | Dùng để |
|---|---|
| **Actually Output** | Ghi việc có kết quả rõ ràng, xếp vào ma trận 4 ô, có hạn chót và thưởng – phạt |
| **Pomodoro** | Đồng hồ tập trung kèm danh sách việc nhỏ trong ngày |
| **Thời khóa biểu** | Lịch tuần cố định, nhập từ file hoặc ảnh chụp |
| **Lộ trình dài hạn** | Việc lâu dài (học ngoại ngữ, học kỹ năng…) được app tự xếp vào giờ trống |
| **Mục tiêu** | Mục tiêu 1 năm → 3 tháng → tuần |
| **Nhật ký** | Viết mỗi ngày, khóa bằng mã PIN |

**Riêng tư là mặc định:**

- Dữ liệu chỉ nằm trên máy của bạn (và các máy bạn tự ghép với nhau). Không có máy chủ, không cloud.
- Không cần tài khoản, không đăng nhập, không quảng cáo, không thu thập thông tin sử dụng.
- App chỉ dùng mạng để tìm và tải bản mới từ GitHub (Windows bật sẵn, tắt được; Android tắt sẵn), đồng bộ giữa các máy cùng Wi-Fi,
  và đọc ảnh lịch bằng AI (nếu bạn cài đặt).
- Nhật ký được mã hóa. AI không bao giờ đọc nhật ký.
- Miễn phí.

---

## 2. Cài đặt

Tải bản mới nhất ở trang tải app: <https://self-manager-1a3.pages.dev>
(hoặc trang phát hành: <https://github.com/Letrung623/Self_Manager/releases/latest>).

### Windows (Windows 10 trở lên, 64-bit)

1. Tải file cài đặt có đuôi `-setup.exe`.
2. Mở file. Bộ cài chưa có chữ ký số nên Windows có thể hiện cảnh báo xanh "Windows protected your PC".
   Bấm **More info** → **Run anyway** (hoặc "Thông tin thêm" → "Vẫn chạy").
3. Làm theo các bước của bộ cài, rồi mở Self Manager từ menu Start.

### Android (Android 7 trở lên)

1. Trên điện thoại, tải file `.apk` từ trang phát hành.
2. Mở file. Android sẽ hỏi quyền **cài ứng dụng không rõ nguồn gốc** cho trình duyệt hoặc trình quản lý file:
   chọn **Cho phép từ nguồn này**, rồi quay lại bấm **Cài đặt**.
3. Lần đầu mở app, Android 13 trở lên sẽ hỏi quyền **thông báo**: nên cho phép để nghe báo hết giờ Pomodoro và nhắc lịch, nhắc hạn chót.

> Bản Android phát hành cho điện thoại chip 64-bit (ARM), tức gần như mọi điện thoại hiện nay.

### Lần mở đầu tiên

App hiện hộp "Chào bạn đến với Self Manager": "Mọi dữ liệu đều nằm trên máy của bạn, không cần tài khoản."

- Gõ tên bạn muốn hiển thị (có thể bỏ trống), bấm "Bắt đầu".
- Hoặc bấm "Bỏ qua". Đổi tên sau trong "Cài đặt" → "Thời gian làm việc & Tên".

App bắt đầu trống, không có dữ liệu mẫu. Trên máy tính, các tính năng nằm ở thanh bên trái; trên điện thoại,
xem [mục 4](#4-dùng-trên-điện-thoại).

---

## 3. Dùng từng tính năng

### 3.1. Actually Output (ma trận 4 ô)

Chỉ ghi việc có **đầu ra kiểm chứng được**: "Học tiếng Anh" không tính, "Học xong 3 câu giao tiếp" mới tính.

**Bốn ô:**

| Ô | Dành cho | Hạn chót |
|---|---|---|
| **Deadline** | Việc gấp, sắp tới hạn | Không bắt buộc |
| **Quan trọng** | Việc quan trọng, còn thời gian | **Bắt buộc** |
| **Không quan trọng lắm** | Việc phụ | **Bắt buộc** |
| **Nhờ người khác** | Việc giao cho người khác làm | Không bắt buộc |

**Thêm và xếp việc:**

1. Gõ việc vào ô nhập nhanh (ví dụ "Gửi CV thực tập FPT"), bấm Enter hoặc "＋". Việc vào cột chờ xếp.
2. Kéo thẻ việc thả vào một ô.
3. Nếu thả vào "Quan trọng" hoặc "Không quan trọng lắm", app hỏi "Chọn hạn chót" (giờ gợi ý 21:00).
   Bấm "Đưa vào ô". Hạn chót phải ở tương lai.
4. Bấm vào tên việc để mở "Chi tiết việc": sửa tên, hạn, "Nhờ ai", "Địa chỉ / Link", "Ghi chú",
   "🎁 Thưởng nếu xong", "⚡ Phạt nếu trễ", hoặc "Xóa".

**Tự đẩy sang Deadline:** việc ở "Quan trọng" / "Không quan trọng lắm" còn **3 ngày hoặc ít hơn** tới hạn sẽ tự
chuyển sang ô Deadline, kèm nhãn "↪ tự đẩy từ …". Nếu khi xếp mà đã còn dưới 3 ngày, app báo
"Còn dưới 3 ngày nên việc vào thẳng ô Deadline".

**Quá hạn:** việc ở ô Deadline qua hạn chót mà chưa xong sẽ có nhãn đỏ "Quá hạn" và kích hoạt hình phạt
(xem [3.7](#37-thưởng--phạt)).

**Xong việc:** tick "Đánh dấu xong". Nếu việc có thưởng, app nhắc "🎁 Thưởng: …". Việc xong nằm ở
"Những việc đã xong"; bấm "↩ Hoàn lại" để đưa về ô cũ nếu lỡ tay.

### 3.2. Pomodoro & việc nhỏ

**Danh sách "Việc nhỏ hôm nay":**

1. Gõ việc nhỏ (ví dụ "Viết mục 3.3"), Enter hoặc "Thêm".
2. Tick khi xong. Lỡ tick sai thì bấm "↶ Undo".
3. Sắp xếp bằng cách kéo dòng hoặc nút ↑ ↓. Việc chưa tick đầu tiên là việc "đang làm".
4. Nút "…" trên mỗi dòng: đổi tên, bật "🔁 Lặp lại hằng ngày", đặt "🎁 Thưởng" / "⚡ Phạt" riêng, hoặc xóa.

Qua 00:00: việc chưa xong ở lại; việc đã xong biến mất; việc lặp hằng ngày hiện lại chưa tick.
Hết ngày mà còn việc chưa tick thì có thể bị phạt (nếu bạn đặt câu phạt).

**Đồng hồ:** có hai đồng hồ, bấm vào ô để chọn: "Làm + Nghỉ" (mặc định 4 vòng 25 phút làm + 5 phút nghỉ) và
"Chuẩn bị" (mặc định 10 phút để chia nhỏ việc, hết giờ thì dừng). Chuẩn bị chỉ chạy khi bạn chọn nó.

1. Chỉnh số phút "Chuẩn bị", "Làm", "Nghỉ" nếu muốn.
2. Với "Làm + Nghỉ", chọn chế độ: "Liền mạch" (tự chạy hết 4 phiên) hoặc "Ngắt quãng" (hết mỗi vòng thì dừng, bạn bấm Chạy tiếp).
3. Bấm "▶ Chạy". Có "⏸ Tạm dừng" và "↺ Quay lại" (về đầu pha hiện tại). Đổi sang đồng hồ kia khi đang chạy dở thì
   app hỏi trước; phần dở không được tính, phiên đã xong vẫn giữ.
4. Hết mỗi pha, Windows đổ chuông và hiện thông báo; Android hiện thông báo "⏱ Hết giờ Pomodoro".

Bộ đếm "Hôm nay: x/4 phiên" chỉ tính pha làm chạy trọn. Đồng hồ không tự tick việc nhỏ, bạn tự tick.

### 3.3. Thời khóa biểu

Lịch cố định lặp lại mỗi tuần, chia theo buổi: Sáng 07:00–11:35 · Chiều 13:00–17:30 · Tối 18:30–21:00
(bật thêm Buổi khuya 21:11–06:00 trong "Cài đặt" → "Mở rộng thời gian làm việc").

**Bước 1 — Nhập dữ liệu.** Chọn một trong ba cách:

| Cách | Ghi chú |
|---|---|
| "Tải file lịch" | Excel (.xlsx), .csv, lịch .ics hoặc PDF bản in từ trang trường. Không cần mạng. Chỉ có trên máy tính |
| "Nhập từ ảnh (AI)" | Ảnh chụp lịch (.png, .jpg). **Cần cài AI trước** (xem dưới) và **cần internet** |
| "Tự nhập tay" | Tạo lịch trống rồi tự thêm sự kiện |

PDF dạng ảnh scan (không có chữ chọn được) thì không đọc bằng file được: hãy chụp/xuất thành ảnh rồi dùng "Nhập từ ảnh (AI)".

**Cài AI đọc ảnh** ("Cài đặt" → "Đọc ảnh bằng AI"):

1. Bấm "Nhập khóa API", chọn nhà cung cấp (Groq, Claude, OpenAI, Gemini, DeepSeek, GLM, Qwen) và dán khóa API
   bạn tự đăng ký ở nhà cung cấp đó.
2. Đặt "Mã PIN AI" 6 số (dùng mỗi lần đọc ảnh). Bấm "Kiểm tra kết nối" để thử.
3. Trên laptop đã cài sẵn chương trình AI (ví dụ Claude Code), có thể dùng "AI có sẵn trên máy" → "Quét AI trên máy"
   → "Dùng để đọc ảnh" thay cho khóa API.

Ảnh được thu nhỏ và xóa thông tin vị trí/máy chụp trước khi gửi. Chỉ ảnh đó được gửi đi.

**Bước 2 — Rà soát & chỉnh sửa.** Máy đọc có thể sai, nên luôn kiểm lại:

- Dòng tô vàng là chỗ cần xem lại. Nhãn đỏ báo lỗi: "Thiếu thông tin", "Ngoài khung buổi", "Trùng giờ", "Dưới 15 phút".
- Sửa bằng ✎, xóa bằng 🗑, thêm bằng "+ Thêm sự kiện". Mỗi sự kiện thuộc một "đầu việc" có màu riêng.

**Bước 3 — Kích hoạt.** Hết lỗi thì bấm "Xong → Xem lịch". Lịch mới thành lịch đang dùng; trước đó lịch cũ vẫn giữ nguyên.
Xem lại các lịch cũ ở "Các lịch đã tạo".

### 3.4. Lộ trình dài hạn

Cho những việc không có hạn chót nhưng cần đều đặn (học Docker, luyện tiếng Anh…). App tự tìm giờ trống trong
thời khóa biểu và xếp vào.

1. Bấm "+ Thêm việc dài hạn", gõ tên.
2. Chọn "Mức ưu tiên": "Ít quan trọng · 1 buổi/tuần", "Quan trọng · 2 buổi/tuần" hoặc "Rất quan trọng · 3 buổi/tuần".
3. Chọn thời lượng mỗi buổi (30–240 phút, mặc định 120).
4. Bấm "🧭 Xếp lịch". Các buổi hiện trên thời khóa biểu với viền đứt và biểu tượng 🧭.

Lịch cố định luôn được ưu tiên: thêm sự kiện đè lên buổi 🧭 thì buổi 🧭 tự dời chỗ khác. Nếu hết chỗ, việc hiện
"Thiếu N buổi"; hãy bấm "Xếp lại" sau khi dọn lịch, hoặc bật Buổi khuya. Khung "Quỹ giờ trong tuần" cho biết còn bao nhiêu giờ trống.

### 3.5. Mục tiêu

Ba tầng: **1 năm → 3 tháng → tuần**.

1. Bấm "+ Mục tiêu năm". Dùng nút "＋" trên một dòng để thêm mục tiêu con.
2. Tick ô vuông khi đạt. Mục tiêu 3 tháng có thanh % theo số mục tiêu tuần đã đạt.
3. Ở mục tiêu tuần: "→ Actually Output" biến nó thành việc trong cột chờ xếp; "→ Lộ trình" mở hộp thêm việc dài hạn.
4. Bấm tên để sửa hoặc "Xóa" (xóa mục tiêu cha sẽ xóa cả các mục tiêu con, app hỏi lại trước).

### 3.6. Nhật ký

**Lần đầu:**

1. Vào "Nhật ký", đặt mã PIN 6 số, nhập lại để xác nhận.
2. App hiện **"Mã khôi phục"** dạng `XXXX-XXXX-XXXX-XXXX`.

> ⚠ **Chép mã khôi phục ra giấy hoặc nơi an toàn.** Mã chỉ hiện một lần. Quên PIN mà mất mã này thì
> **không ai lấy lại được nhật ký**, kể cả người làm app. Mã này cũng cần khi khôi phục nhật ký từ bản sao lưu sang máy khác.

**Viết:** mở khóa bằng PIN, gõ vào ô "Hôm nay thế nào?". App tự lưu sau 1 giây ngừng gõ.
Xem trang cũ ở cột "Xem lại"; muốn sửa thì bấm "✎ Chỉnh sửa" rồi "Lưu".

**Khóa:** bấm "🔒 Khóa lại", chuyển sang trang khác, hoặc để app ở nền quá 60 giây thì nhật ký tự khóa.

**Quên PIN:** bấm "Quên PIN? Dùng mã khôi phục", nhập mã và PIN mới.
Nhập sai PIN từ lần thứ 5, app bắt chờ (30 giây, rồi lâu dần tới tối đa 1 giờ). App không bao giờ xóa dữ liệu vì nhập sai.

**Đổi PIN / tạo mã khôi phục mới:** "Cài đặt" → "Bảo mật Nhật ký" → "Đổi mã PIN" hoặc "Tạo mã" (mã cũ hết hiệu lực).

### 3.7. Thưởng – Phạt

App không ép buộc gì: bạn tự đặt câu thưởng/phạt bằng chữ, app nhắc và chờ bạn tự xác nhận.

**Đặt mặc định** ở "Cài đặt" → "Thưởng – Phạt mặc định" (để trống nếu không dùng):

- 🎁 "Khi xong hết danh sách Pomodoro trong ngày"
- ⚡ "Khi có việc Quá hạn ở ô Deadline"
- ⚡ "Khi hết ngày chưa xong danh sách Pomodoro"

**Đặt riêng** cho từng việc (trong "Chi tiết việc") hoặc từng việc nhỏ (nút "…"). Việc quá hạn có cả phạt
mặc định lẫn phạt riêng thì áp cả hai. Mỗi việc chỉ bị phạt một lần.

**Khi bị phạt:** trang Actually Output hiện hộp "⚡ Hình phạt đã kích hoạt" và dải đỏ "Đang chịu phạt".
Bấm "Đã chịu phạt" khi bạn đã thực hiện, hoặc "Để sau". Nếu bạn thật ra đã xong việc trên máy khác trước hạn
nhưng chưa kịp đồng bộ, phạt sẽ tự hủy sau khi hai máy đồng bộ.

### 3.8. Giao diện của riêng bạn

"Cài đặt" → "Tạo giao diện của riêng bạn" → chọn thiết kế cho laptop hoặc điện thoại:

1. Tả giao diện bạn muốn, thêm ảnh nếu thích (PNG, JPG, WebP, tối đa 5 MB), rồi bấm "✨ Nhờ AI thiết kế". Cần AI trên máy hoặc khóa API
   như phần đọc ảnh lịch. Chưa có AI thì chọn một giao diện mẫu, hoặc mở "Chỉnh tay".
2. Xem trước. Ưng thì "Áp dụng"; chưa ưng thì tả thêm và "Làm lại".

Bố cục và dữ liệu không đổi. Muốn về như cũ: bấm "Khôi phục mặc định", hoặc **Ctrl+Alt+0** trên máy tính. App giữ 10 giao diện gần nhất để dùng lại.

### 3.9. Nhắc nhở

App báo trước 15 phút khi sắp tới một sự kiện trong thời khóa biểu đang dùng, và trước hạn chót 1 ngày, 1 giờ.
Bật tắt từng loại và đổi số phút ở "Cài đặt" → "Nhắc nhở". Hai máy đã ghép thì cả hai cùng nhắc.

- **Windows:** app cần đang chạy, nên đóng cửa sổ là app xuống khay và tự mở cùng Windows. Không muốn vậy thì tắt
  "Chạy ngầm và tự mở cùng Windows". Mở máy lên thì cửa sổ app hiện phóng to. Tắt hẳn: chuột phải biểu tượng ở khay → "Thoát". Máy tắt hoặc đang ngủ thì không nhắc được.
- **Android:** vẫn nhắc khi app đã đóng. Quá 14 ngày không mở app thì hết nhắc, mở lại là có tiếp.

---

## 4. Dùng trên điện thoại

Mọi tính năng của bản máy tính đều có, bố cục cho ngón tay.

**Thanh tab dưới cùng:** "Actually Output" · "Pomodoro" · "Lịch" · "Thêm" (Mục tiêu, Lộ trình, Nhật ký, Cài đặt).

**Actually Output trên điện thoại:**

- Mỗi lúc hiện một ô. Chạm tab ô (Deadline, Quan trọng, Không QT, Nhờ người) hoặc **vuốt ngang** để đổi ô.
- Việc mới gõ ở "Nhập nhanh" thành chip chờ xếp. **Chạm** chip để chọn ô, hoặc **giữ và kéo** chip thả lên tab ô.
- Nút tròn để đánh dấu xong, "⋯" để chuyển ô, chạm tên để xem chi tiết.

**Lịch:** xem từng ngày chia theo buổi, hoặc "Rà soát & sửa". Trên điện thoại không có nhập file lịch;
nhập file trên máy tính rồi đồng bộ sang, hoặc dùng "Nhập từ ảnh (AI)".

**Widget màn hình chính:**

1. Giữ tay trên màn hình chính → **Widget** → tìm **Self Manager**.
2. Chọn "Actually Output · 4 ô" (xem cả 4 ô) hoặc "Actually Output · từng ô" (nhỏ, bấm ‹ › để đổi ô).
3. Widget hiện số việc, 3 việc đầu mỗi ô, số phiên Pomodoro hôm nay và giờ đồng bộ gần nhất.
   Chạm để mở app. Widget chỉ để xem, cập nhật khi dữ liệu trong app thay đổi.

**Đồng bộ nền:** mặc định điện thoại chỉ đồng bộ khi đang mở app. Muốn đồng bộ cả khi tắt màn hình:
"Cài đặt" → "Đồng bộ nền" → bật "Đồng bộ cả khi tắt màn hình". Sẽ có một thông báo cố định
"Self Manager đang đồng bộ" và tốn pin hơn một chút.

---

## 5. Ghép máy & đồng bộ

Hai máy (ví dụ laptop và điện thoại) dùng chung dữ liệu, **trao đổi trực tiếp qua Wi-Fi**, không qua internet hay máy chủ.

**Ghép lần đầu:**

1. Cả hai máy mở Self Manager và **vào cùng một mạng Wi-Fi**.
2. Máy A: "Cài đặt" → "Đồng bộ thiết bị" → "Hiện mã QR".
3. Máy B: "Cài đặt" → "Đồng bộ thiết bị" → "📷 Quét mã QR", hướng camera vào mã (hoặc "Chọn ảnh mã QR").
4. Thấy "Đã ghép đôi với …" là xong. Mã QR tự đổi sau vài phút và chỉ dùng được một lần.
5. Nếu cả hai máy đều đã có nhật ký, app hỏi PIN nhật ký của **cả hai** máy để gộp làm một.
   Sau đó mọi máy dùng chung một PIN.

**Sau khi ghép:** cứ hai máy cùng Wi-Fi và cùng mở app là tự đồng bộ hai chiều. Trạng thái hiện ở góc app:
"Đã đồng bộ", "Đang đồng bộ", "Mất kết nối" hoặc "Chưa ghép máy". Ghép được nhiều máy.

**Gỡ ghép:** bấm "Gỡ" cạnh tên máy. Mỗi máy vẫn giữ nguyên dữ liệu đang có.

**Không thấy nhau? Thử lần lượt:**

| Triệu chứng / thông báo | Cách xử lý |
|---|---|
| "Hai máy phải chung Wi-Fi và cùng mở app." | Kiểm tra cùng tên Wi-Fi, mở app trên cả hai máy |
| Windows hỏi quyền mạng | Chọn **cho phép ở mạng riêng (Private)**. Nếu lỡ chặn, đặt Wi-Fi nhà là mạng Private trong cài đặt Windows |
| Wi-Fi quán cà phê, trường học, mạng "khách" | Các mạng này hay chặn máy thấy nhau. Dùng Wi-Fi nhà, hoặc cho laptop bắt điểm phát Wi-Fi của điện thoại |
| "Đồng hồ hai máy lệch nhau quá 1 giờ…" | Chỉnh giờ hai máy cho đúng, đồng bộ sẽ tự chạy tiếp |
| "Hãy cập nhật app trên máy kia." | Cài cùng phiên bản Self Manager trên các máy |
| "Mã QR đã hết hạn, hãy quét mã mới" | Bấm "Hiện mã QR" lại trên máy kia |

---

## 6. Sao lưu, cập nhật, báo lỗi

### Sao lưu & khôi phục

Nên sao lưu định kỳ ra USB hoặc ổ khác, nhất là trước khi đổi máy.

**Lưu:** "Cài đặt" → "Sao lưu" → "Lưu bản dự phòng ra file". Đặt mật khẩu (ít nhất 8 ký tự), bấm "Lưu".
App tự lưu vào thư mục **Downloads**, bạn chép file đó ra USB hoặc máy khác. File có đuôi `.smbackup` và được mã hóa bằng mật khẩu đó.

> ⚠ Quên mật khẩu sao lưu thì không mở được file. Nhật ký trong file chỉ mở được trên máy khác nếu bạn có **mã khôi phục**.

**Khôi phục:** "Cài đặt" → "Sao lưu" → "Khôi phục từ file" → chọn file → nhập mật khẩu → "Kiểm tra file"
(xem trước có bao nhiêu việc, lịch, mục tiêu, trang nhật ký) → "Khôi phục & gộp dữ liệu".

Khôi phục là **gộp**: dữ liệu mới hơn trên máy không bị xóa. Trên máy mới, sau khi khôi phục, nhật ký cần mã khôi phục để mở lần đầu.
Khóa API của AI không nằm trong bản sao lưu, phải nhập lại.

**Trên Windows, app còn tự giữ một bản sao mỗi ngày** (3 ngày gần nhất, cập nhật mỗi giờ) ở `C:\Users\<tên bạn>\.self-manager\data`. Gỡ app không xóa thư mục này. Lỡ mất dữ liệu, app tự hỏi khôi phục khi mở.
Các bản sao này không có mật khẩu (nhật ký bên trong vẫn được mã hóa).

### Cập nhật

| Nền tảng | Cách lên bản mới |
|---|---|
| **Android** | "Cài đặt" → "Cập nhật ứng dụng" → bật "Tự cập nhật phiên bản mới" (mặc định tắt). Cho phép "Cài ứng dụng không rõ nguồn gốc" khi được hỏi. Mỗi ngày một lần, khi mở app và đang dùng Wi-Fi, app tự tìm và cài bản mới |
| **Windows** | Từ bản 0.4.2, app tự tải bản mới rồi báo ở góc màn hình. Bấm "Cập nhật" là app cài và tự mở lại, dữ liệu giữ nguyên. Bản cũ hơn: tải bộ cài mới một lần và chạy đè lên. Tắt hoặc kiểm tra ngay ở "Cài đặt" → "Cập nhật ứng dụng" |

Khi đã ghép máy, nên cập nhật tất cả máy lên cùng phiên bản.

### Gửi báo cáo lỗi

1. "Cài đặt" → "Báo lỗi" → "Xuất báo cáo lỗi", chọn nơi lưu file `.txt`.
2. Gửi file đó cho người phát triển (ví dụ đính kèm khi tạo issue trên GitHub).

File chỉ có phiên bản, hệ điều hành, giờ và mã lỗi, **không có nội dung của bạn**. App không tự gửi đi đâu.

---

## 7. Câu hỏi thường gặp

**Dữ liệu của tôi nằm ở đâu?**
Chỉ trong máy của bạn (và các máy bạn đã ghép). Không có máy chủ nào giữ dữ liệu.

**Quên PIN nhật ký thì sao?**
Dùng "Quên PIN? Dùng mã khôi phục". Mất cả PIN lẫn mã khôi phục thì chỉ còn cách xóa nhật ký và tạo lại
(nhật ký cũ mất hẳn). Các phần khác của app không bị ảnh hưởng.

**Đổi máy mới thì làm sao?**
Cách 1: cài app trên máy mới rồi ghép với máy cũ bằng QR, chờ đồng bộ xong.
Cách 2: lưu bản dự phòng trên máy cũ, khôi phục trên máy mới (cần mật khẩu sao lưu và mã khôi phục nhật ký).

**Không có mạng thì có dùng được không?**
Được. Mọi tính năng chạy offline, trừ đọc ảnh và thiết kế giao diện bằng AI (cần internet) và đồng bộ (cần chung Wi-Fi, không cần internet).

**Tắt app thì Pomodoro và hạn chót có chạy không?**
Có tính bù: mở lại app, đồng hồ, việc quá hạn và qua ngày được cập nhật đúng thời gian đã trôi qua.
Trên Android, thông báo hết giờ Pomodoro vẫn hiện dù app đang ở nền. Nhắc nhở thì xem [3.9](#39-nhắc-nhở).

**Có phải trả tiền hay đăng ký không?**
Không. App miễn phí, không tài khoản.

**Sao Windows báo app "không an toàn"?**
Bộ cài chưa mua chữ ký số nên Windows cảnh báo. Chỉ tải từ trang phát hành chính thức ở trên.

**Một phạt có bị nhắc mãi không?**
Không. Mỗi việc chỉ bị phạt một lần; bấm "Đã chịu phạt" là dải đỏ biến mất.

**Hai máy cùng sửa một việc khi chưa đồng bộ thì sao?**
App gộp theo từng phần: phần nào sửa sau thì giữ phần đó. Nhật ký cùng ngày viết trên hai máy được nối lại, không mất chữ.

### Hạn chế đã biết

- Trên Android, đọc ảnh bằng AI có thể chưa chạy ổn. Nếu gặp lỗi, hãy làm trên máy tính.
- Nút Back của Android chưa đóng được hộp thoại; dùng nút ✕ hoặc "Hủy".
- Hình phạt Pomodoro phát sinh lúc nửa đêm chỉ hiện khi bạn mở trang Actually Output.
- Pomodoro chưa có nút dừng hẳn; đồng hồ về trạng thái chờ sau khi chạy hết 4 vòng.

---

## 8. Dành cho lập trình viên

Tài liệu kỹ thuật (tiếng Việt) nằm trong thư mục `docs/`:

- [docs/README.md](docs/README.md) — bản đồ tài liệu, bắt đầu từ đây.
- [docs/spec/](docs/spec/) — đặc tả chi tiết hành vi từng tính năng, dữ liệu, commands, build & phát hành.
- [docs/design/](docs/design/) — triết lý thiết kế, màu sắc, component, checklist khi thêm tính năng mới.

---

## 9. Giấy phép

Mã nguồn dùng giấy phép [PolyForm Noncommercial 1.0.0](LICENSE.md): được xem, dùng, sửa và chia sẻ cho mục đích **phi thương mại**.
Không được bán hay dùng để kinh doanh nếu chưa có sự đồng ý của tác giả. Thư viện, font và biểu tượng của bên thứ ba giữ giấy phép riêng của chúng.
