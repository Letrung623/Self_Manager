---
summary: Các mảnh UI dùng lại được (class CSS tiếng Việt và component Svelte), khi nào dùng, mẫu markup và trạng thái.
code: [ui/src/base.css, ui/src/mobile/mobile.css, ui/src/components/ConfirmDialog.svelte, ui/src/mobile/BottomSheet.svelte, ui/src/lib/uiState.svelte.ts, ui/src/App.svelte, ui/src/pages/RoadmapPage.svelte, ui/src/pages/SettingsPage.svelte]
related: [colors.md, shape-type-spacing.md, layout-motion.md, accessibility.md]
---
# Thành phần giao diện

App **không dùng UI kit**. Thành phần chủ yếu là **class CSS toàn cục** trong
[`base.css`](../../ui/src/base.css) (lấy từ mockup) cộng vài component Svelte nhỏ. Màn mới phải ghép từ
các mảnh này trước khi nghĩ tới class mới. Tên class tiếng Việt không dấu: `nut` = nút, `the` = thẻ,
`o` = ô, `dong` = dòng, `phu` = phụ, `nho` = nhỏ.

## 1. Nút

| Class | Khi dùng | Hình |
|---|---|---|
| `.nut` | Hành động chính, **tối đa 1 mỗi vùng** ("Lưu", "+ Thêm việc dài hạn") | Nền `--chinh`, chữ trắng, bóng cứng `0 3px 0 --chinh-dam`; hover lún 1px |
| `.nut-phu` | Hành động phụ ("Hủy", "Bỏ qua", "Xuất báo cáo lỗi") | Nền trắng, viền `--vien-dam`; hover viền `--chu` |
| `.nut-nho` | Thao tác nhỏ trong dòng ("Ẩn mã") | 12.5px, bo 8px; hover viền + chữ `--chinh` |
| `.nut-icon` | Nút chỉ có ký hiệu (✕, ✎, ↑, ↓, …, ☰) | 32×32 trong suốt; hover nền `--be-mat-2`. **Bắt buộc `aria-label`** |
| `.nut-nguy` | Thêm vào `.nut-phu` cho nút xoá ("Xóa") | Chữ `--nguy-hiem` |
| `.nut-vang` | Thêm vào `.nut` cho hành động "nghi thức" quan trọng (mở khoá nhật ký, "Tôi đã chép lại") | Nền `--nhan`, viền + bóng cứng `--chu` |

Mẫu:
```svelte
<button class="nut" data-id="nut-them-lo-trinh" onclick={...}>+ Thêm việc dài hạn</button>
<button class="nut-phu nut-nguy" style="margin-right:auto" data-id="dm-o-xoa">Xóa</button>
<button class="nut-icon" aria-label="Đóng" onclick={...}>✕</button>
```
- Nút xoá trong chân hộp thoại đứng **bên trái** (`margin-right:auto`), Hủy + hành động chính bên phải.
- **Disabled:** dùng thuộc tính `disabled`; hiện **chưa có style riêng** (dùng mặc định trình duyệt).
- **Trên điện thoại** (`.dt-app`): `.nut`, `.nut-phu` cao tối thiểu 44px, bo 12px; `.nut-icon` 44×44.

## 2. Thẻ và bố cục trong trang

| Class | Khi dùng |
|---|---|
| `.trang` | Khung nội dung mỗi trang desktop (cột, `gap: 20px`) |
| `.tieu-de-trang` | Đầu trang: `h1` + `.mo-ta` bên trái, nút chính bên phải |
| `.the` | Hộp nội dung trắng, viền, bo `--bo`, `--bong` |
| `.the-tieu-de` | Hàng tiêu đề trong thẻ: `h2` + nút |
| `.hang` / `.hang-gian` | Hàng flex có wrap / hàng hai đầu (space-between) |
| `.luoi`, `.luoi-2` | Lưới `gap: 16px` / hai cột (về 1 cột khi ≤ 900px) |
| `.*-bo-cuc` | Bố cục riêng từng trang: nội dung + cột phải 270–300px (`ao-`, `sua-`, `lo-trinh-`, `nk-`) |
| `.the-dt` | Thẻ của vỏ điện thoại (bo 16px, đệm 14px) |

Mẫu trang:
```svelte
<section data-page data-id="trang-lo-trinh" data-feature="lo-trinh">
  <div class="trang">
    <div class="tieu-de-trang">
      <div><h1>Lộ trình dài hạn</h1><p class="mo-ta">…</p></div>
      <button class="nut" data-id="nut-them-lo-trinh">+ Thêm việc dài hạn</button>
    </div>
    <section class="the" data-id="…"><div class="the-tieu-de"><h2>…</h2></div> … </section>
  </div>
</section>
```

## 3. Chữ

`.mo-ta` (mô tả 14px, `--chu-phu`), `.nho` (12.5px, `--chu-phu`), `.nhan-o` (nhãn trường, 13px đậm).
Điện thoại thêm `.goi-y` (gợi ý) và `.loi` (lỗi, `--do` đậm). Desktop **chưa có class lỗi**: các trang
đang viết `<p class="nho" style="color:var(--nguy-hiem);font-weight:700">` (chỉ `DevicePairing.svelte`
có `.loi` cục bộ). Lỗi mới nên theo đúng mẫu này cho tới khi có class chung.

## 4. Ô nhập và chọn

| Class | Khi dùng | Trạng thái |
|---|---|---|
| `.o-dien` | Mọi `input`, `select`, `textarea` trên desktop/trang dùng chung | Focus: viền `--chinh` + vòng `0 0 0 3px --chinh-nhat` |
| `.dt-app .o` | Ô nhập trong màn riêng của điện thoại | Cao 46px, chữ 16px; focus viền `--chinh` |
| `.nhom-o` | Bọc `label.nhan-o` + ô nhập thành cột | |
| `.o-tick` | Checkbox "xong" (vuông bo 6px) | Checked: nền `--chinh` + ✓ trắng |
| `.cong-tac` | Công tắc bật/tắt (checkbox `appearance:none`) | Checked: nền `--chinh`, núm trượt (0.15s) |
| `.chon-che-do` | Chọn 1 trong vài chế độ (segmented, radio ẩn) | Đang chọn: nền trắng + `--bong` |
| `.chon-uu-tien` | Thẻ radio lớn có mô tả | Đang chọn: viền `--chu`, nền `--nhan-nhat`, bóng cứng |
| `.mau-chon` | Chọn màu đầu việc (ô 26px) | `.dang-chon`: vòng `--chu` 2.5px |
| `.vung-tha-file` | Vùng thả file, luôn kèm nút "Chọn file" | Viền đứt 2px |

Mẫu trường:
```svelte
<div class="nhom-o">
  <label class="nhan-o" for="lt-o-ten">Tên việc</label>
  <input id="lt-o-ten" class="o-dien" placeholder="Ví dụ: …" data-id="lt-o-ten" bind:value={fTitle} />
</div>
```
Placeholder bắt đầu bằng "Ví dụ: …". Ô không có nhãn hiện thì phải có `aria-label`.

## 5. Dòng cài đặt

`.dong-cai-dat`: hàng `.gian` (tiêu đề `<b>` + giải thích `.nho`) bên trái, điều khiển bên phải
(`.cong-tac`, `.nut-phu`, `.o-dien`). Dùng cho **mọi tuỳ chọn mới**, nhất là tuỳ chọn dùng mạng.
```svelte
<div class="dong-cai-dat">
  <div class="gian"><b>Tự cập nhật phiên bản mới</b><p class="nho">Giải thích làm gì, khi nào.</p></div>
  <input type="checkbox" class="cong-tac" data-id="cd-cong-tac-cap-nhat" aria-label="Tự cập nhật phiên bản mới" />
</div>
```
Thẻ cài đặt mới: một `<section class="the" data-id="cd-…" data-feature="cai-dat">` trong
[`SettingsPage.svelte`](../../ui/src/pages/SettingsPage.svelte) hoặc component riêng trong
`ui/src/components/` (như `UpdateSettings.svelte`). Tuỳ chọn chỉ có trên Android thì ẩn hẳn trên
desktop (component trả về rỗng khi `available` false).

## 6. Chip, chấm, dải

| Class | Nghĩa |
|---|---|
| `.chip` | Nhãn nhỏ trung tính (pill) |
| `.chip-do` | Cảnh báo đỏ: "Quá hạn", "Thiếu n buổi" |
| `.chip-vang` | Cần chú ý nhẹ: "kiểm tra lại giờ", số phiên ở đầu trang |
| `.chip-xanh` | Tích cực / đang hoạt động: "▶ đang làm", "Đang dùng", "✓ n" |
| `.chip-dt`, `.chip-dt.do` | Bản điện thoại của chip / chip đỏ |
| `.cham` | Ô màu 12px (đầu việc, buổi) kèm tên |
| `.den` + `.den-xanh` / `.den-xam` | Đèn trạng thái đồng bộ, luôn kèm chữ |
| `.dai.dai-phat` | Dải đỏ báo đang chịu phạt, đặt đầu trang |
| `.dai.dai-thuong` | Dải vàng chanh có bóng cứng, báo phần thưởng |
| `.canh-bao-full` | Hộp cảnh báo nền đỏ nhạt |
| `.rong` | Trạng thái rỗng (điện thoại: khung viền đứt) |

## 7. Hộp thoại (desktop và trang dùng chung)

Khung `.o-bat-len` (lớp phủ) › `.o-bat-len-than` (hộp, rộng tối đa 480px) › `-dau` / `-noi` / `-cuoi`.
```svelte
{#if open}
<div class="o-bat-len" data-id="o-them-lo-trinh">
  <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-them-lo-trinh-tieu-de">
    <div class="o-bat-len-dau">
      <h2 id="o-them-lo-trinh-tieu-de">Thêm việc dài hạn</h2>
      <button class="nut-icon" data-id="o-them-lo-trinh-dong" aria-label="Đóng" onclick={close}>✕</button>
    </div>
    <div class="o-bat-len-noi"> …trường… </div>
    <div class="o-bat-len-cuoi">
      <button class="nut-phu" onclick={close}>Hủy</button>
      <button class="nut" onclick={save}>Lưu</button>
    </div>
  </div>
</div>
{/if}
```
- Đóng bằng ✕, nút Hủy và **Escape** (mỗi trang tự nghe `keydown` trên `window`). Đóng là không lưu.
- Bấm ra ngoài: `use:dismissOutside`, và `closeOrAsk` để hỏi khi có chữ chưa lưu ([`dismiss.ts`](../../ui/src/lib/dismiss.ts)).
  Hiện chỉ Actually Output dùng. `BottomSheet` có sẵn cả hai (prop `dirty`) và vuốt xuống để đóng.
- `data-id` của hộp: `o-<tên>`; tiêu đề `o-<tên>-tieu-de`; nút đóng `o-<tên>-dong`.
- Rộng hơn thì đặt `style="width:min(620px,100%)"` trên `.o-bat-len-than` (mẫu "Các lịch đã tạo").
- Trong vỏ điện thoại hộp thoại này vẫn dùng được (z-index 60, nằm trên sheet).

## 8. `ConfirmDialog` — xác nhận

[`ConfirmDialog.svelte`](../../ui/src/components/ConfirmDialog.svelte) gắn một lần ở mỗi vỏ. Gọi qua
`askConfirm` trong [`uiState.svelte.ts`](../../ui/src/lib/uiState.svelte.ts):
```ts
askConfirm({
  title: 'Xóa khóa API?',
  body: 'Khóa API sẽ bị xóa trên máy này và mọi máy đã ghép. …',
  confirmLabel: 'Xóa khóa',   // mặc định 'Xóa'
  danger: true,               // mặc định true: nút đỏ --nguy-hiem
  onConfirm: async () => { … }
});
```
- Dùng cho **mọi thao tác phá huỷ hoặc mất dữ liệu**: xoá, gỡ máy, bỏ thay đổi chưa lưu.
- `onConfirm` ném lỗi → hiện toast lỗi, hộp vẫn đóng. Nút xác nhận bị `disabled` khi đang chạy.
- Escape đóng hộp này trước các hộp khác (bắt sự kiện ở pha capture). `data-id="o-xac-nhan"`.

## 9. Toast — thông báo ngắn

`showToast(msg, ms = 2600, action?)` trong [`uiState.svelte.ts`](../../ui/src/lib/uiState.svelte.ts). Desktop vẽ
`.thong-bao-nho` (nền `--chu`, viền trái `--nhan`, giữa đáy); điện thoại vẽ `.thong-bao` trên thanh tab
(trên nút tròn "Ghi chú mới" khi nút đó đang hiện).
Có `role="status"`. Dùng cho kết quả thao tác và lỗi không gắn với trường nào. Lỗi của trường trong
hộp thoại thì hiện ngay trong hộp, không dùng toast.

## 10. `BottomSheet` — tấm trượt từ đáy (chỉ điện thoại)

[`BottomSheet.svelte`](../../ui/src/mobile/BottomSheet.svelte): thay cho hộp thoại trong màn riêng của
điện thoại (`TodayScreen`, `CalendarScreen`, chào mừng).
```svelte
<BottomSheet id="sheet-chuyen-o" title="Xếp vào ô nào?" onClose={() => (sheet = null)}>
  <div><label class="nhan-o" for="s-ten">Tên việc</label><input class="o" id="s-ten" data-id="s-ten" /></div>
  {#if err}<p class="loi" role="alert" data-id="s-loi">{err}</p>{/if}
  <div class="hai">
    <button class="nut-phu" data-id="s-huy">Hủy</button>
    <button class="nut" data-id="s-luu">Lưu</button>
  </div>
</BottomSheet>
```
- Props: `id` (thành `data-id` của sheet, tiêu đề `<id>-tieu-de`), `title`, `onClose`, nội dung là children.
- Đóng khi chạm lớp phủ hoặc Escape. Có tay nắm trang trí ở đầu, cao tối đa 86%.
- `data-id` sheet: `sheet-<tên>`; trường trong sheet dùng tiền tố ngắn (`s-`, `k-`).
- Hai nút cuối xếp `.hai` (2 cột bằng nhau): Hủy trái, hành động chính phải.

## 11. Mảnh riêng của điện thoại (`mobile.css`)

`.chon-o` (lưới 2 cột chọn ô, viền trái màu ô), `.dai-ngay` (dải 7 ngày, `.nay` có chấm, `.chon` nền
`--chu`), `.hai` (2 cột), `.chip-dt`, `.rong`, `.tieu-de` (đầu màn: `h1` + `p`). Tất cả chỉ sống
trong `.dt-app`.

## 12. Thành phần nghiệp vụ dùng lại

| Mảnh | Ở đâu | Ghi chú |
|---|---|---|
| Thẻ việc `.the-viec` | Ma trận desktop | tay nắm `.tay-nam`, `.o-tick`, `.ten-viec`, `.phu` (chip), `.chuyen-o` |
| Dòng việc nhỏ `.dong-viec-nho` | Pomodoro | `.so-thu-tu`, `.len-xuong` (↑ ↓) |
| Bước `.buoc` | Nhập TKB 3 bước | `.xong` / `.dang` |
| Ổ khoá `.man-khoa`, `.hop-khoa`, `.cham-pin`, `.ban-phim` | Nhật ký | PIN 6 số |
| `.dong-thiet-bi`, `.qr`, `.khung-quet` | Ghép máy | |
| Component cài đặt | `ui/src/components/*Settings.svelte`, `DevicePairing.svelte` | Mỗi cái là một thẻ `.the` tự nạp dữ liệu |

Cần mảnh mới: viết CSS **dùng token**, đặt class tiếng Việt. Dùng cho một trang → `<style>` trong
component (Svelte tự giới hạn phạm vi). Dùng ≥ 2 trang → thêm vào `base.css` (hoặc `mobile.css` nếu chỉ
điện thoại) và ghi vào file này. Đừng trùng tên class toàn cục có sẵn (ví dụ `TodayScreen` dùng lại tên
`.ma-tran` của desktop nên ăn thêm luật lưới của `base.css`).
