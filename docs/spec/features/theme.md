---
summary: Người dùng tự thiết kế giao diện (màu, nền, font, hình khối, biểu tượng, trang trí, hiệu ứng nhẹ) bằng AI, mẫu có sẵn hoặc chỉnh tay; AI chỉ tạo JSON, core kiểm tra rồi mới đổi thành biến CSS; giao diện riêng cho laptop và điện thoại, lưu 10 phiên bản, luôn về được mặc định.
code: [crates/core/src/theme/mod.rs, crates/core/src/theme/schema.rs, crates/core/src/theme/color.rs, crates/core/src/theme/presets.rs, crates/core/src/theme/pictures.rs, crates/core/src/theme/prompt.rs, crates/app/src/commands.rs, ui/src/lib/theme.svelte.ts, ui/src/lib/themeChoices.json, ui/src/lib/themeIcons.ts, ui/src/components/ThemeStudio.svelte, ui/src/components/ThemePickers.svelte, ui/src/components/ThemePreview.svelte, ui/src/components/ThemeBackdrop.svelte, ui/src/components/AreaIcon.svelte, ui/src/Root.svelte, ui/src/base.css]
tables: [setting, theme_version]
related: [settings.md, ai-reading.md, sync-pairing.md, ../data-model.md, ../commands.md, ../../design/colors.md]
---
# Giao diện của riêng bạn

## Mục đích

Cho người dùng đổi vẻ ngoài của app theo ý mình bằng lời nói, không cần biết code. Chỉ đổi vẻ ngoài: bố cục, chức năng
và dữ liệu không đổi. AI không viết HTML/CSS/JS chạy trong app; nó chỉ điền một file JSON có khuôn cố định.

## Hành vi

**Cài đặt → "Tạo giao diện của riêng bạn"** (`cd-giao-dien`), có trên cả hai vỏ:

1. "Thiết kế cho laptop" (`cd-giao-dien-laptop`) / "Thiết kế cho điện thoại" (`cd-giao-dien-phone`). Thiết kế được cho
   máy kia; giao diện sang máy kia qua đồng bộ.
2. Tả mong muốn (`cd-gd-mo-ta`, ≤ 1000 ký tự), thêm ảnh nếu muốn (`cd-gd-them-anh`). Ảnh có viền đậm sẽ gửi kèm cho AI (tối đa 4).
3. "✨ Nhờ AI thiết kế" (`cd-gd-thiet-ke`). AI đang chọn trên máy → không hỏi gì thêm; khoá API đã lưu → nhập mã PIN AI
   (`cd-gd-pin`); không có cả hai → dòng hướng dẫn, vẫn dùng được mẫu và chỉnh tay.
4. Xem trước (`cd-giao-dien-xem-truoc`): khung laptop hoặc điện thoại vẽ bằng chính class và biến CSS của app. App **chưa đổi**.
5. "Áp dụng" (`cd-gd-ap-dung`, tuỳ chọn "Dùng cho cả laptop và điện thoại" `cd-gd-ca-hai`), "✨ Làm lại" (gửi ý mới kèm bản đang
   xem), hoặc "Hủy" (`cd-gd-huy`).

**Giao diện mẫu** (`cd-gd-mau`): Mộng mơ, Hacker, Tối giản, Đêm yên. **Chỉnh tay** (`cd-gd-mo-chinh-tay`): mọi giá trị của JSON, mỗi
lần đổi đi qua `theme.check` rồi hiện ở phần xem trước. **Phiên bản cũ và file** (`cd-gd-mo-phien-ban`): "Dùng lại", "Xuất ra file",
"Nhập từ file".

**Về mặc định:** nút "↺ Khôi phục mặc định" (`cd-giao-dien-khoi-phuc`, màu cố định nên đọc được với mọi giao diện) hoặc
**Ctrl+Alt+0** ở bất kỳ trang nào.

## Quy tắc

- **BR-THEME-01 Một cửa kiểm tra.** Mọi giao diện (AI, file, chỉnh tay, từ máy kia, phiên bản cũ) đi qua
  [`Theme::read`](../../../crates/core/src/theme/schema.rs). Nó **chép từng trường đã biết**, nên trường lạ không bao giờ tới trang. Màu
  phải là hex; số bị kẹp trong khoảng; còn lại phải nằm trong danh sách. Sai → từ chối cả file, giao diện đang dùng giữ nguyên.
- **BR-THEME-02 Không có đường ra ngoài.** JSON không chứa CSS, URL hay đường dẫn. Ảnh chỉ được nhắc bằng id của ảnh đã lưu. Font, biểu tượng
  (Lucide), sticker (emoji) đều đóng gói sẵn; danh sách chung cho Rust và UI ở [`themeChoices.json`](../../../ui/src/lib/themeChoices.json).
- **BR-THEME-03 Luôn đọc được.** Chữ, chữ phụ, màu cảnh báo và thành công được chỉnh tới tương phản WCAG AA (4,5:1) trên nền và thẻ. Chữ trên nền
  màu đậm dùng biến `--tren-*` do core tính. Nền ảnh có lớp phủ tối thiểu đủ cho chữ chính.
- **BR-THEME-04 Ý nghĩa màu giữ nguyên.** Màu đậm của 4 ô ma trận và của đầu việc không đổi theo giao diện; màu nhạt được pha lại theo màu thẻ.
- **BR-THEME-05 AI.** Lời nhắc gồm khuôn JSON, danh sách lựa chọn, một mẫu và mong muốn của người dùng. Câu trả lời sai được gửi lại kèm lỗi, tối đa
  **2 lần thử lại**, rồi báo lỗi. Model không nhận ảnh → tự gửi lại không kèm ảnh. Khoá API và PIN theo quy tắc của [ai-reading.md](ai-reading.md).
- **BR-THEME-06 Ảnh.** PNG, JPG, WebP, ≤ 5 MB, nhận dạng bằng nội dung chứ không bằng tên; không nhận SVG vì có thể chứa code. Ảnh được xoay theo EXIF,
  thu nhỏ, nén lại (mất hết EXIF: vị trí, máy chụp). Tối đa 12 ảnh. AI chỉ nhận bản thu nhỏ của ảnh được chọn.
- **BR-THEME-07 Phiên bản.** Mỗi lần áp dụng lưu một phiên bản ở máy đó, giữ 10 bản gần nhất mỗi loại máy. "Dùng lại" kiểm tra lại như file mới.
- **BR-THEME-08 Không cản thao tác.** Lớp nền và trang trí nằm sau nội dung, `pointer-events: none`, `aria-hidden`. Hiệu ứng tắt khi hệ
  điều hành bật giảm chuyển động (trừ các dòng trượt ra khi đang kéo thả trên desktop).
- **BR-THEME-09 File chia sẻ** (JSON, có dấu `self_manager_theme`) kèm ảnh. Nhập vào chỉ **xem trước**; ảnh trong file đi qua BR-THEME-06.

## Trạng thái & lỗi

| Reason | Thông báo / kết quả |
|---|---|
| `invalid_theme` | "File giao diện không hợp lệ: …" |
| `not_a_theme_file` | "Đây không phải file giao diện của Self Manager" |
| `no_theme` | "Đang dùng giao diện mặc định, chưa có gì để xuất" |
| `theme_image_not_found`, `theme_version_not_found` | "Không tìm thấy ảnh này" / "Không tìm thấy phiên bản này" |
| `too_many_images` | Đã đủ 12 ảnh, hoặc chọn quá 4 ảnh cho một lần thiết kế |
| `theme_write_failed` | "Không lưu được file giao diện vào nơi đã chọn" |

Ảnh bị xoá mà giao diện còn nhắc tới: phần đó không hiện, phần còn lại vẫn dùng được.

## Dữ liệu

- `setting` (đồng bộ, có trong sao lưu): `theme_laptop`, `theme_phone` (JSON giao diện, `null` = mặc định), `theme_image:<mã băm>` (tên, kích thước, dữ liệu
  base64). Để trong bảng có sẵn nên máy còn chạy bản cũ vẫn đồng bộ được.
- `theme_version` (chỉ ở máy): `id`, `device`, `created_at`, `name`, `theme`.

## Commands

`theme.get`, `theme.presets`, `theme.check`, `theme.apply`, `theme.reset`, `theme.restore`, `theme.design`, `theme.import`, `theme.export`,
`theme.images`, `theme.imageData`, `theme.imageAdd`, `theme.imageDelete` — xem [commands.md](../commands.md). App AI qua MCP không có tool nào cho giao diện.

## Giao diện

[`Root.svelte`](../../../ui/src/Root.svelte) tải giao diện của máy này, đặt biến CSS lên `<html>`
([`paint`](../../../ui/src/lib/theme.svelte.ts)), vẽ [`ThemeBackdrop`](../../../ui/src/components/ThemeBackdrop.svelte) và bắt phím tắt. Trang trí ở 5 vị trí cố định:
cạnh tên trang, góc phải trên, thanh trên cùng, góc phải dưới, chỗ đang trống. Viết CSS mới sao cho đổi được theo giao diện:
[design/colors.md](../../design/colors.md) mục 11.

## Kiểm thử

- Rust: [`theme.rs`](../../../crates/core/tests/theme.rs) và test trong `crates/core/src/theme/`.
- UI: [`theme.test.ts`](../../../ui/src/tests/theme.test.ts).
- App thật: [verify feature theme](../../../.claude/skills/verify-self-manager/features/theme.md).

## Ghi chú

- Widget Android và hộp thoại của hệ điều hành không đổi theo giao diện.
- Ảnh nằm trong cơ sở dữ liệu chứ không thành file rời, để đồng bộ và sao lưu cùng giao diện.
- Danh sách phiên bản không đồng bộ: mỗi máy có lịch sử riêng.
- Khi một máy chưa cập nhật bản có tính năng này, nó vẫn nhận và giữ các dòng `theme_*` nhưng không hiện gì.
