---
summary: Trang Ghi chú viết bằng Markdown (tiêu đề, ô tick, danh sách, chữ đậm, ảnh hiện ngay khi gõ), tự lưu, đồng bộ và sao lưu; sửa ở hai máy thì giữ cả hai bản; laptop lưu được ra một thư mục file .md, đồng bộ hai chiều; mỗi ghi chú có màu hoặc chủ đề riêng.
code: [crates/core/src/notes/mod.rs, crates/core/src/notes/images.rs, crates/core/src/notes/folder.rs, crates/core/src/notes/folder_text.rs, crates/app/src/note_folder.rs, crates/app/src/note_desktop.rs, ui/src/components/MissingNoteFiles.svelte, crates/app/src/note_images.rs, crates/core/src/sync/merge.rs, crates/core/src/service.rs, crates/app/src/commands.rs, migrations/0006_note.sql, migrations/0007_note_image.sql, migrations/0008_note_file.sql, migrations/0009_note_color.sql, crates/core/src/notes/looks.rs, ui/src/lib/noteLooks.ts, ui/src/components/NoteColors.svelte, ui/src/pages/NotesPage.svelte, ui/src/lib/noteEditor.ts, ui/src/lib/noteFolds.ts, ui/src/lib/noteImages.ts, ui/src/lib/noteWindow.ts, ui/src/NoteWindow.svelte, crates/app/src/note_windows.rs, crates/app/src/note_widgets.rs, crates/app/gen/android/app/src/main/java/app/selfmanager/android/NoteWidgets.kt, ui/src/mobile/route.ts]
tables: [note, note_image, note_file]
related: [sync-pairing.md, sync-protocol.md, backup.md, data-copies.md, mobile-android.md, ../data-model.md, ../commands.md]
---
# Ghi chú

## Mục đích

Chỗ viết nhanh mọi thứ không phải là việc: danh sách mua đồ, ý tưởng, nội dung cần nhớ. Mở ra là gõ được, không cần
bấm Lưu, có trên mọi máy đã ghép. Chữ lưu ở dạng Markdown thường, đọc được bằng Obsidian.

## Hành vi

- Desktop: menu "Ghi chú" (`[data-id=menu-ghi-chu]`), danh sách bên trái (`[data-id=ds-ghi-chu]`), trang soạn bên phải
  (`[data-id=soan-ghi-chu]`). Điện thoại: tab "Ghi chú" (`[data-id=tab-ghi-chu]`) giữa Lịch và Thêm; mở một ghi chú thì
  danh sách ẩn đi, "← Ghi chú" (`[data-id=gc-ve]`) để quay lại. Cửa sổ desktop hẹp dưới 860 px cũng xếp như vậy.
- Danh sách xếp theo lần sửa mới nhất: tên ("Chưa có tên" nếu trống), một dòng trích không có ký hiệu Markdown, giờ sửa.
- "＋ Ghi chú mới" (`[data-id=nut-them-ghi-chu]`) mở trang trống, con trỏ ở ô tên; Enter xuống phần nội dung. Ghi chú chỉ
  được tạo khi đã có chữ, nên mở rồi đóng không để lại gì. Trên điện thoại nút này là dấu ＋ tròn nổi ở góc dưới bên phải.
- Thanh công cụ dính ở trên khi cuộn: `gc-tieu-de` (chữ thường → `#` → `##` → `###` → chữ thường), `gc-o-tick`,
  `gc-gach-dong`, `gc-dam` (Ctrl+B), `gc-ma` (khối code). Áp cho mọi dòng đang chọn; bấm lần nữa thì bỏ.
- Hoàn tác `gc-hoan-tac` (Ctrl+Z) và làm lại `gc-lam-lai` (Ctrl+Y, Ctrl+Shift+Z) ở đầu thanh công cụ, cho nội dung, ô tick, ảnh, định dạng và
  tên ghi chú, theo đúng thứ tự đã làm. Phím tắt cũng chạy khi con trỏ ở ô tên hoặc chưa ở trong bài, và trong cửa sổ nổi. Nút mờ khi không còn
  bước nào. Kết quả được tự lưu như khi gõ (BR-NOTE-32).
- Khối code: bấm `gc-ma`, hoặc gõ ```` ``` ````, `'''` hay `"""` ở dòng riêng rồi Enter; app tự thêm dòng đóng và lưu thành ```` ``` ````. Tự gõ dòng đóng rồi
  Enter thì ra khỏi khối. Enter ở dòng `'''` / `"""` của đoạn dán vào thì cả cặp thành khối code.
  Bôi đen đoạn đã có `'''` / `"""` ở đầu và cuối rồi bấm `gc-ma` thì hai dòng đó thành dòng mở và đóng. Hai dòng này chỉ hiện khi
  con trỏ ở trong khối. Chữ trong khối giữ nguyên, `#` không thành tiêu đề.
- Thu gọn theo tiêu đề: ▾ (`gc-gap`) trước tiêu đề ẩn mọi thứ bên dưới tới tiêu đề cùng cấp hoặc cao hơn; ▸ hoặc "…" mở lại. Bàn phím:
  Ctrl+Shift+[ ở dòng tiêu đề. Tiêu đề không có gì bên dưới thì không có nút.
- Gõ thẳng Markdown cũng ra kết quả ngay: `# `, `- `, `- [ ] `, `1. `, `> `, `**đậm**`, `*nghiêng*`, `~~gạch~~`, `` `mã` ``,
  `---`. Ký hiệu chỉ hiện ở chỗ con trỏ đang đứng. Enter trong danh sách tạo mục tiếp theo, Enter ở mục trống thì thoát
  danh sách; Tab / Shift+Tab trong danh sách thụt vào / ra.
- Điện thoại: khi bàn phím mở, trang co lại vừa phần màn hình còn trống và ẩn thanh tab, nên thanh công cụ luôn bấm được.
- Bấm ô tick để đánh dấu xong; dòng xong bị gạch ngang và mờ đi.
- Thêm ảnh: nút `[data-id=gc-anh]` (chọn một hay nhiều ảnh), dán (Ctrl+V, hoặc "Dán" trên điện thoại), hoặc kéo file ảnh
  vào trên desktop. Ảnh nằm trên dòng riêng ở chỗ con trỏ; trong lúc xử lý, trạng thái là "Đang thêm ảnh…". Dán thứ có cả chữ
  lẫn ảnh (Word, Excel) thì lấy chữ. Backspace cạnh ảnh xoá ảnh, Ctrl+Z lấy lại.
- Nhấn giữ ảnh 1 giây trên điện thoại, hoặc bấm chuột phải trên desktop → menu `[data-id=gc-menu-anh]`: "Copy ảnh"
  (`gc-anh-copy`) để dán sang app khác, "Lưu ảnh" (`gc-anh-luu`) vào thư mục Downloads (desktop) hoặc
  `Pictures/Self Manager` trong Thư viện ảnh (điện thoại).
- Bôi đen đoạn có cả chữ và ảnh rồi copy như thường: app nhận HTML có ảnh, app chỉ nhận chữ thì được Markdown.
- Ảnh chưa tới máy này hiện "Ảnh chưa đồng bộ tới máy này", tự hiện khi ảnh tới.
- Tự lưu sau 0,6 giây ngừng gõ, và ngay khi mở ghi chú khác, đổi trang hoặc rời app. `[data-id=gc-trang-thai]`: "Đã lưu" /
  "Đang lưu…" / "Chưa lưu được" (tự thử lại sau 5 giây; rời đi thì hỏi "Bỏ thay đổi?").
- ⚙ trong trang soạn → "Xóa ghi chú" (`[data-id=gc-xoa]`) hỏi lại rồi xoá trên mọi máy đã ghép.
- Ghi chú đang mở được sửa ở máy khác → chữ mới hiện ngay nếu ở đây không có gì chưa lưu; bị xoá ở máy khác → đóng lại,
  toast "Ghi chú này đã được xóa".

### Màu ghi chú

⚙ trong trang soạn → "Màu ghi chú" (`[data-id=gc-mau]`) mở bảng chọn (`[data-id=gc-bang-mau]`). Bấm là đổi ngay, bảng vẫn mở để thử màu
khác; ✕ (`gc-mau-dong`), Escape hoặc bấm ra ngoài để đóng. Mỗi lựa chọn là `gc-mau-<id>`, mặc định là `gc-mau-mac-dinh`. Ô đang chọn có dấu ✓, viền
dày và tên gạch chân.

| Nhóm | Tên | `id` |
|---|---|---|
| Màu | Mặc định | `null` |
| Màu | Vàng, Cam, Hồng, Tím | `yellow`, `orange`, `pink`, `purple` |
| Màu | Xanh dương, Xanh ngọc, Xanh lá | `blue`, `teal`, `green` |
| Chủ đề | Giấy nhớ (nếp gấp ở góc), Giấy kẻ ô, Đêm sao (nền tối) | `sticky`, `grid`, `night` |
| Chủ đề | Hoa đào, Sóng biển | `blossom`, `sea` |

Màu hiện ở thẻ trong danh sách, trang soạn, cả cửa sổ nổi (gồm thanh trên) và widget; đổi ở một chỗ thì chỗ khác và máy đã ghép đổi theo.
Widget một trang có nền, viền, màu chữ và hình của chủ đề; hình đứng yên ở góc hoặc nền widget, không cuộn theo chữ. Ô tick, link và khối code
trong widget không có màu riêng như trong app, vì widget chỉ có các dòng chữ. Widget danh sách có chấm tròn màu trước tên.

Chữ widget: tiêu đề 20sp, nội dung 18sp, dòng trích trong danh sách 16sp (`res/values/dimens.xml`), phóng theo cỡ chữ của điện thoại.
Dòng dài tự xuống dòng; tiêu đề, tên và dòng trích tối đa 2 dòng.

### Đưa ghi chú ra màn hình chính

⚙ (`[data-id=gc-cai-dat]`) trong trang soạn → "Thêm trang này vào màn hình chính" (`[data-id=gc-them-man-hinh]`). Trang trống
thì toast "Ghi chú này còn trống".

- **Desktop**: mở cửa sổ nhỏ, không viền, chỉ có ghi chú đó. Thanh trên (`gc-thanh-noi`) có tiêu đề, ghim, đóng; dưới là nội dung.
  Không có hàng nút định dạng: gõ Markdown, Ctrl+B, dán ảnh vẫn dùng được. "Đã lưu" không hiện; chỉ báo khi đang thêm ảnh hoặc
  chưa lưu được. Bấm tiêu đề để sửa, nắm tiêu đề hay thanh trên mà kéo để di chuyển, kéo mép để đổi cỡ. `gc-ghim` giữ cửa sổ trên mọi cửa sổ khác và
  tự hiện lại sau khi tắt bật máy (BR-NOTE-23), `gc-dong` lưu rồi đóng. Chọn lại
  mục trên thì đưa cửa sổ đang có ra trước. App mở lại (kể cả tự mở cùng Windows) thì các cửa sổ mở lại đúng chỗ, đúng cỡ, đúng ghim.
- **Điện thoại**: hệ thống hỏi thêm widget "Ghi chú · một trang". Launcher không hỗ trợ thì toast "Không thêm được vào màn hình
  chính của máy này". Widget này không có trong danh sách chọn widget, vì phải thêm từ một ghi chú.
- Widget "Ghi chú · danh sách" lấy từ danh sách widget của điện thoại: 50 ghi chú mới nhất, ＋ mở trang mới kèm bàn phím.
- Chạm một dòng trong widget mở đúng ghi chú đó. Widget chỉ để xem; nội dung đổi thì vẽ lại sau 0,5 giây khi app còn chạy.
- Ghi chú bị xoá → cửa sổ nổi tự đóng, widget ghi "Ghi chú này đã được xóa".

### Lưu ghi chú ra thư mục (laptop)

⚙ cạnh "＋ Ghi chú mới" (`[data-id=gc-cai-dat-chung]`) hoặc ⚙ trong trang soạn → "Chọn thư mục lưu…"
(`[data-id=gc-chon-thu-muc]`). Chưa chọn thì ghi chú chỉ nằm trong app.

- Mỗi ghi chú là một file `<tên>.md` trong thư mục, ảnh nằm trong `images/`. Sửa trong app thì file đổi sau khoảng nửa giây.
- Sửa, đổi tên hoặc thêm file bằng Obsidian (hay app khác) thì app nhận sau 2–3 giây rồi đồng bộ sang điện thoại như mọi ghi
  chú. App đang tắt thì nhận khi mở lại.
- Thư mục đã có file `.md` → hỏi trước khi đưa chúng vào app.
- File biến mất khỏi thư mục → sau khoảng 3 giây, hỏi "Xóa ghi chú?" ở trang nào cũng được. "Xóa ghi chú" xoá trên mọi máy; "Hủy" giữ
  ghi chú và ghi lại file. Mất nhiều file cùng lúc thì hỏi một lần.
- Dưới tiêu đề trang có đường dẫn (`[data-id=gc-thu-muc]`) và lỗi nếu có (`[data-id=gc-loi-thu-muc]`).
- "Đổi thư mục lưu…" ghi mọi ghi chú sang thư mục mới; "Thôi lưu ra thư mục" (`[data-id=gc-bo-thu-muc]`) dừng hẳn. File ở
  thư mục cũ được giữ nguyên trong cả hai trường hợp.

## Quy tắc

- **BR-NOTE-01** Tên tối đa 200 ký tự, được để trống. Nội dung tối đa 500 000 ký tự. Xuống dòng lưu là `\n`.
- **BR-NOTE-02** Mỗi lần lưu kèm `version` đã đọc. `version` cũ hơn bản đang có → chữ vừa gõ được lưu vào ghi chú, bản kia
  thành ghi chú riêng tên "<tên> (bản khác)" (`kept_other_copy: true`). Chữ không đổi thì không ghi gì.
- **BR-NOTE-03** Hai máy cùng sửa khi chưa đồng bộ → giữ cả hai: bản sửa sau giữ ghi chú, bản kia thành "(bản khác)". Bản
  trống hoặc giống hệt thì không tách. Id của bản tách tính từ ghi chú và lần sửa, nên máy nào gộp cũng ra cùng một ghi chú.
- **BR-NOTE-04** Một máy xoá, máy kia sửa mà chưa biết → ghi chú còn lại với chữ vừa sửa.
- **BR-NOTE-05** Xoá là bia mộ (`deleted_at`) và xoá sạch tên, nội dung khỏi hàng.
- **BR-NOTE-06** App AI qua MCP không đọc được ghi chú.
- **BR-NOTE-07** Trong nội dung, ảnh là link Markdown `![](images/<id>.<png|jpg|webp|gif>)`. `id` là 32 ký tự hex đầu của
  SHA-256 nội dung file, nên cùng một ảnh chỉ lưu một lần và ảnh không bao giờ bị sửa. Core kiểm tra lại `id` với dữ liệu nhận về.
- **BR-NOTE-08** Trước khi lưu, UI thu ảnh về cạnh dài tối đa 2048 px và mã hoá lại, nên thông tin vị trí và máy chụp bị bỏ.
  PNG giữ là PNG nếu ≤ 1 MiB, còn lại thành JPEG ≤ 1,9 MiB nền trắng. GIF ≤ 1,9 MiB giữ nguyên để còn chuyển động. Core từ chối
  file > 2 MiB hoặc không phải PNG/JPG/WebP/GIF.
- **BR-NOTE-09** Ảnh không còn ghi chú nào dùng được giữ thêm 30 ngày rồi xoá khỏi máy (kiểm tra mỗi ngày). Mỗi máy tự dọn, không
  gửi lệnh xoá. Chèn lại ảnh vào ghi chú, hoặc ghi chú sống lại sau một lần xoá, thì ảnh được gửi lại cho máy kia.
- **BR-NOTE-10** Cửa sổ nổi và widget là của riêng từng máy, không đồng bộ. Đóng cửa sổ hay gỡ widget không xoá ghi chú.
- **BR-NOTE-11** Còn cửa sổ nổi thì đóng cửa sổ chính chỉ ẩn nó xuống khay. Đóng ghi chú nổi cuối cùng khi cửa sổ chính đang ẩn, đã
  tắt chạy ngầm và Pomodoro không chạy thì app thoát.
- **BR-NOTE-12** Chỗ cũ nằm ngoài mọi màn hình (đã rút màn hình phụ) thì cửa sổ mở ở chỗ mặc định, vẫn giữ cỡ.
- **BR-NOTE-13** Widget một trang hiện tối đa 100 dòng, 300 ký tự mỗi dòng, khoảng 8000 ký tự; ảnh hiện là "[ảnh]".
- **BR-NOTE-14** Thư mục lưu là của riêng từng laptop, không đồng bộ, không vào file sao lưu. App chỉ nhìn các file `.md` nằm ngay trong
  thư mục, bỏ qua thư mục con, file ẩn và mọi loại file khác.
- **BR-NOTE-15** File và ghi chú cùng đổi từ lần khớp trước → giữ cả hai theo BR-NOTE-02: chữ trong file ở lại ghi chú, bản trong app thành
  "(bản khác)" và có file riêng.
- **BR-NOTE-16** Không mở được thư mục (rút ổ, đổi tên) thì app không động vào gì và không coi là file bị xoá.
- **BR-NOTE-17** Xoá ghi chú trong app hoặc từ máy khác → file vào Thùng rác của Windows. File đã được sửa mà app chưa nhận thì ghi chú
  sống lại với chữ trong file. Ổ không có Thùng rác (ổ mạng, một số USB) thì Windows xoá thẳng.
- **BR-NOTE-18** Tên file là tên ghi chú, ký tự Windows cấm thành `-`, tối đa 120 ký tự; trùng tên thì thêm " (2)", " (3)". Tên ghi
  chú trong app không bị đổi theo. Đổi tên file bên ngoài thì đổi tên ghi chú.
- **BR-NOTE-19** App ghi ra file tạm rồi mới thay file thật, và không thay file vừa bị đổi. File phải yên 1 giây mới được đọc. Nội dung
  file nhận từ ngoài không bị viết lại cho tới khi ghi chú được sửa trong app.
- **BR-NOTE-20** File không phải chữ UTF-8 hoặc dài hơn 500 000 ký tự được báo tên trên trang và để nguyên.
- **BR-NOTE-21** Ảnh trong file (`![[x.png]]`, `![](x.png)`) nằm ở thư mục gốc, `images/` hoặc đường dẫn con được đưa vào app, ảnh
  tĩnh lớn hơn 2 MiB được thu nhỏ. Đường dẫn ra ngoài thư mục, link web và ảnh không thấy được giữ nguyên là chữ.
- **BR-NOTE-22** App không xoá file trong `images/`, kể cả khi không ghi chú nào còn dùng.

- **BR-NOTE-23** Còn ghi chú đang ghim (`gc-ghim`) thì app tự mở cùng Windows, kể cả khi đã tắt "Chạy ngầm và tự mở cùng Windows". Bỏ ghim
  hoặc đóng ghi chú ghim cuối cùng thì theo lại công tắc đó.
- **BR-NOTE-24** Thu gọn chỉ là cách hiển thị: không đổi chữ, không lưu, không đồng bộ; mở lại ghi chú thì mọi mục đều mở. Mục đang thu gọn
  tự mở khi nội dung hoặc tiêu đề của nó đổi, để không có chữ nào bị ẩn mà không có nút mở.
- **BR-NOTE-25** Dòng trích và widget bỏ dòng ```` ``` ````, giữ nguyên chữ trong khối code.
- **BR-NOTE-26** Đổi màu không phải là sửa chữ: `version` và giờ sửa giữ nguyên, thứ tự danh sách không đổi, file `.md` không bị ghi lại, không
  hiện "Đang lưu…". Màu không nằm trong file `.md`.
- **BR-NOTE-27** Màu có stamp riêng (`versions.color`). Một máy đổi màu, máy kia sửa chữ thì giữ cả hai, không sinh "(bản khác)"; hai máy cùng đổi màu
  thì lần sau thắng. Bản "(bản khác)" cùng màu với ghi chú gốc. Đổi màu không làm sống lại ghi chú đã bị xoá ở máy khác.
- **BR-NOTE-28** Chỉ nhận `id` trong bảng trên khi chọn. `id` lạ từ app mới hơn hiện như mặc định, được giữ và chuyển tiếp nguyên vẹn.
- **BR-NOTE-29** App 0.6.0 chưa có màu: nó vẫn đồng bộ và mở file sao lưu bình thường, không hiện màu, và sửa chữ ở đó không làm mất màu ở máy mới. Khi máy
  đó được cập nhật, app xin lại toàn bộ dữ liệu một lần (`received_seq = 0`) nên màu hiện ra. File sao lưu do 0.6.0 xuất không có màu;
  khôi phục nó không xoá màu đang có.
- **BR-NOTE-30** Mỗi màu tự mang đủ màu nền, chữ, viền, link nên trông như nhau dưới mọi giao diện của app. Mọi chữ đạt WCAG AA (4,5:1) trên nền và
  trên từng màu của hình trang trí; viền ô tick đạt 3:1.
- **BR-NOTE-31** Cửa sổ nổi không có ô ở taskbar và không nằm trong Alt+Tab. Bấm Win+D (hiện desktop) thì mọi ghi chú nổi vẫn thấy, kể cả
  chưa ghim; mở lại một app thì ghi chú chưa ghim lùi ra sau app đó. Bị app khác che thì gọi lên bằng Win+D, hoặc mở lại từ trang Ghi chú.
- **BR-NOTE-32** Lịch sử hoàn tác là của lần mở ghi chú đó: mở ghi chú khác hoặc đóng lại thì hết, không lưu, không đồng bộ. Chữ nhận từ máy khác
  không nằm trong lịch sử, nên hoàn tác chỉ gỡ phần đã sửa ở đây; tên vừa đổi ở máy khác thì các bước đổi tên cũ hơn không còn tác dụng.

Gộp dựa vào cột `seen` (JSON: mỗi máy → stamp mới nhất mà bản này đã thấy). Bản đã thấy bản kia thì thay nó; không bên nào
thấy bên nào thì là hai lần sửa riêng.

## Trạng thái & lỗi

| Mã | `reason` | Thông báo |
|---|---|---|
| `VALIDATION` | `note_title_too_long` | "Tên ghi chú dài tối đa 200 ký tự" |
| `VALIDATION` | `note_too_long` | "Ghi chú này dài quá, hãy tách thành nhiều ghi chú" |
| `NOT_FOUND` | `note_not_found` | "Không tìm thấy ghi chú này" |
| `VALIDATION` | `note_color_unknown` | "Không có màu ghi chú này" |
| `VALIDATION` | `note_image_invalid` | "Chỉ nhận ảnh PNG, JPG, WebP hoặc GIF" |
| `VALIDATION` | `note_image_too_large` | "Ảnh này lớn quá" |
| `NOT_FOUND` | `note_image_not_found` | "Ảnh này chưa có trên máy" |
| `IO` | `note_window_failed` | "Không mở được cửa sổ ghi chú" |
| `UNSUPPORTED` | `no_note_window` | "Chỉ máy tính có cửa sổ ghi chú" (Android) |
| `VALIDATION` | `note_folder_unusable` | "Không dùng được thư mục này" |
| `UNSUPPORTED` | `no_note_folder` | "Chỉ máy tính lưu ghi chú ra thư mục" (Android) |
| `IO` | `note_image_save_failed` | "Không lưu được ảnh" |
| `IO` | `note_image_copy_failed` | "Không copy được ảnh" |
| `IO` | `note_image_paste_failed` | "Không đọc được ảnh vừa copy" |

## Dữ liệu

Bảng `note`: `title`, `body`, `seen`, `color` (NULL là mặc định) ([data-model.md](../data-model.md)). Bảng `note_image`: `data` (file ảnh ở dạng base64),
`unused_since` (chỉ ở máy này). Cả hai có trong đồng bộ, file sao lưu và bản sao tự động.
Bảng `note_file` (chỉ ở máy này) nhớ file nào thuộc ghi chú nào và nội dung lúc khớp lần cuối.
App bản cũ chưa có bảng này nên từ chối dữ liệu có ghi chú (`bad_data`): phải cập nhật app trên cả hai máy.

## Commands

| Command | Input | Output |
|---|---|---|
| `note.list` | – | `{notes: NoteItem[]}` |
| `note.get` | `{id}` | `Note {id, title, body, version, updated_at, color}` |
| `note.create` | `{title, body}` | `Note` |
| `note.save` | `{id, title, body, version}` | `{note, kept_other_copy}` |
| `note.setColor` | `{id, color}` (`null` là mặc định) | `Note` |
| `note.delete` | `{id}` | `{}` |
| `note.imageAdd` | `{data}` (base64) | `{name}` (`<id>.<đuôi>`) |
| `note.imageGet` | `{id}` | `{mime, data}` |
| `note.imageSave` | `{id}` | `{file_name, place}` |
| `note.imageCopy` | `{id}` | `{}`; chỉ Android, desktop copy ngay trong UI |
| `note.imagePasted` | – | `{data}` hoặc `{data: null}`; ảnh trong clipboard Android |
| `note.pin` | `{id}` | `{added}` |
| `note.unpin` | `{id}` | `{}`; chỉ desktop |
| `note.setOnTop` | `{id, on_top}` | `{}`; chỉ desktop |
| `note.widgetTarget` | – | `{target: {id} \| null}`; `id: null` là trang mới |
| `note.showKeyboard` | – | `{}`; chỉ Android |
| `note.folder` | – | `{path, problem, skipped, missing: {id, title}[]}`; `problem` là `unavailable`, `write_failed` hoặc `null`; chỉ desktop |
| `note.folderCheck` | `{path}` | `{files}`: số file `.md` đang có; chỉ desktop |
| `note.folderSet` | `{path}` (`null` là thôi) | như `note.folder`; chỉ desktop |
| `note.folderMissing` | `{ids, delete}` | như `note.folder`; chỉ desktop |

Sự kiện: `data_changed` với vùng `notes`; `note_folder_changed` với nội dung như `note.folder`.

## Giao diện

[`NotesPage.svelte`](../../../ui/src/pages/NotesPage.svelte) dùng chung cho desktop và điện thoại. Trình soạn
[`noteEditor.ts`](../../../ui/src/lib/noteEditor.ts) là CodeMirror 6: văn bản gốc luôn là Markdown, phần hiển thị chỉ là
lớp trang trí nên không bao giờ viết lại chữ của người dùng. Phần ảnh ở [`noteImages.ts`](../../../ui/src/lib/noteImages.ts).

[`noteLooks.ts`](../../../ui/src/lib/noteLooks.ts) là danh sách màu. Mỗi màu đặt lại các token màu của app ngay trên phần tử là ghi chú, nên mọi thứ bên
trong đổi theo mà không cần CSS riêng. Thêm màu: thêm vào file đó và [`looks.rs`](../../../crates/core/src/notes/looks.rs) (test so hai bên);
chủ đề có hình thì thêm `widget_note_<id>.xml` và một dòng trong `NoteLook` của `NoteWidgets.kt`.

Widget Android 12+ nhận các dòng cùng lúc với khung. Không dùng `notifyAppWidgetViewDataChanged` ở đó: hệ thống mới vẽ lại
bằng khung cũ và làm mất tên vừa đổi.

WebView Android đưa cho trang một file rỗng khi dán ảnh, nên app đọc clipboard bằng code native (`clipboardImage`). Thu ảnh dùng
`toDataURL`, vì `toBlob` trên Android chờ máy rảnh và mất nhiều giây.

## Kiểm thử

- Rust: `notes::tests` trong [`notes/mod.rs`](../../../crates/core/src/notes/mod.rs);
  `notes_sync_and_separate_edits_are_both_kept`, `a_save_based_on_an_old_version_keeps_the_newer_text_too` trong
  [`sync.rs`](../../../crates/core/tests/sync.rs);
  `images_reach_the_other_device_and_come_back_with_a_moved_link`,
  `only_real_images_are_taken_and_unused_ones_leave_after_a_month`; `ac_57_restore_on_fresh_install`;
  `notes_alone_are_offered_back_and_copies_from_before_notes_still_open`.
- Rust: `notes::folder::tests`, `notes::folder_text::tests` (thư mục lưu).
- Rust (app): `note_windows::tests`, `note_widgets::tests`, `note_folder::tests`.
- Rust: `a_colour_travels_and_never_competes_with_the_text`, `an_app_without_colours_neither_clears_them_nor_passes_on_a_wrong_one`,
  `a_colour_only_a_newer_app_knows_is_kept` trong [`sync.rs`](../../../crates/core/tests/sync.rs);
  `the_first_start_with_colours_asks_the_paired_devices_for_them`; `a_colour_leaves_the_file_and_the_text_alone`.
- UI: [`notes.test.ts`](../../../ui/src/tests/notes.test.ts), [`noteLooks.test.ts`](../../../ui/src/tests/noteLooks.test.ts) (độ tương phản, khớp với Rust và Android).
- App thật: [verify notes.md](../../../.claude/skills/verify-self-manager/features/notes.md).

## Ghi chú

- Hai laptop đã ghép không nên cùng lưu vào một thư mục đám mây (OneDrive, Drive): app và dịch vụ đó sẽ cùng chép một thay đổi, dễ sinh bản trùng.
- Tính năng này không có trong spec gốc ([deviations.md](../deviations.md)).
- `---` ngay dưới một dòng chữ là đường kẻ, không phải tiêu đề kiểu gạch dưới của Markdown.
