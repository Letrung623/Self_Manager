---
summary: Bố cục vỏ desktop và vỏ điện thoại, cách chọn vỏ, kéo thả cùng cách thay thế bằng chạm/bàn phím, và chuyển động đang dùng.
code: [ui/src/Root.svelte, ui/src/lib/shell.ts, ui/src/App.svelte, ui/src/mobile/MobileApp.svelte, ui/src/mobile/route.ts, ui/src/mobile/TodayScreen.svelte, ui/src/mobile/moveTask.ts, ui/src/mobile/CalendarScreen.svelte, ui/src/mobile/MoreScreen.svelte, ui/src/mobile/BottomSheet.svelte, ui/src/pages/ActuallyOutputPage.svelte, ui/src/pages/PomodoroPage.svelte, ui/src/base.css]
related: [principles.md, components.md, shape-type-spacing.md, accessibility.md]
---
# Bố cục và chuyển động

## 1. Chọn vỏ (shell)

[`Root.svelte`](../../ui/src/Root.svelte) hỏi core nền tảng (`api.appState().platform`, thử lại tới 20 lần
cách 100ms khi Android khởi động nguội) rồi gọi `chooseShell` trong
[`lib/shell.ts`](../../ui/src/lib/shell.ts):

- `platform === 'android'` → vỏ điện thoại [`MobileApp.svelte`](../../ui/src/mobile/MobileApp.svelte).
- Còn lại → vỏ desktop [`App.svelte`](../../ui/src/App.svelte).
- Chỉ ở bản dev (Vite dev server): `localStorage['sm-mobile'] = '1'` ép vỏ điện thoại trên Windows
  để thử. Bản build bỏ qua cờ này.

Vỏ **không** đổi theo độ rộng cửa sổ. Cửa sổ desktop hẹp (≤ 900px) chỉ làm bố cục desktop gọn lại.

## 2. Vỏ desktop

```
┌────────────┬──────────────────────────────────────────────┐
│ .thanh-ben │ .dau-trang (sticky): ngày · Tuần N | đồng bộ, ⏱ n/4 phiên │
│  236px     ├──────────────────────────────────────────────┤
│  logo      │ .trang: .tieu-de-trang, rồi thẻ/lưới của trang │
│  menu …    │                                              │
│  Cài đặt ↓ │                                              │
└────────────┴──────────────────────────────────────────────┘
```

- `.khung-trang`: lưới `236px 1fr`. Thanh bên sticky cao 100vh, nền trắng, viền phải.
- Menu `.muc-menu` (biểu tượng ký tự + chữ). Mục đang chọn: nền `--nhan`. "Cài đặt" là `.muc-menu-day`
  nằm đáy, có đường chia phía trên.

| Mục menu | `data-id` | Trang |
|---|---|---|
| ◩ Actually Output | `menu-actually-output` | `ActuallyOutputPage` (trang mở đầu) |
| ⏱ Pomodoro | `menu-pomodoro` | `PomodoroPage` |
| ▦ Thời khóa biểu | `menu-thoi-khoa-bieu` | `TimetablePage` (3 bước: nhập → rà soát & sửa → xem tuần) |
| 🧭 Lộ trình dài hạn | `menu-lo-trinh` | `RoadmapPage` |
| ◎ Mục tiêu | `menu-muc-tieu` | `GoalsPage` |
| ✎ Nhật ký | `menu-nhat-ky` | `DiaryPage` |
| ⚙ Cài đặt | `menu-cai-dat` | `SettingsPage` |

- Đầu trang: `#ngay-hom-nay`, chip đồng bộ `#trang-thai-dong-bo` (đèn + chữ), chip `#chip-dem-pomo`
  (bấm → Pomodoro).
- Chuyển trang: đổi `currentPage`, cuộn về đầu. Rời Nhật ký đang sửa dở → `askConfirm` "Bỏ thay đổi?";
  rời Nhật ký thì lưu nháp và khoá.
- **≤ 900px:** thanh bên thành ngăn kéo `position: fixed` (z 40, rộng 260px), mở/đóng bằng nút ☰
  `#nut-mo-menu`; mọi bố cục nhiều cột về 1 cột; cột nhập nhanh lên đầu (`order: -1`).
- Trang thêm mới: thêm vào `PageKey`, thêm một `.muc-menu` với `data-id="menu-<tên>"`, render trong
  `<main class="vung-chinh">`.

## 3. Vỏ điện thoại

```
┌──────────────────────────────┐
│ .dau: logo · "Thứ Tư, 16/12" │  ← safe-area trên
│        Tuần 51 · đã đồng bộ  [⏱ n/4 phiên] │
├──────────────────────────────┤
│ main.cuon (cuộn dọc)          │
│   màn của tab đang chọn       │
├──────────────────────────────┤
│ nav.tab: AO | Pomodoro | Lịch | Ghi chú | Thêm │  ← safe-area dưới
└──────────────────────────────┘
```

- Gốc `.dt-app` cố định toàn màn (`position: fixed; inset: 0`), cột flex. Mọi CSS điện thoại nằm dưới
  `.dt-app` nên không lọt sang desktop.
- **5 tab** (từ `TABS` trong [`route.ts`](../../ui/src/mobile/route.ts)), icon SVG nét + chữ:

| Tab | `data-id` | Nội dung |
|---|---|---|
| Actually Output | `tab-hom-nay` | [`TodayScreen`](../../ui/src/mobile/TodayScreen.svelte): ma trận dạng bảng vuốt |
| Pomodoro | `tab-pomodoro` | `PomodoroPage` desktop nhúng trong `.nhung` |
| Ghi chú | `tab-ghi-chu` | [`NotesPage`](../../ui/src/pages/NotesPage.svelte): danh sách, mở một ghi chú thì trang soạn thay danh sách; nút ＋ tròn nổi trên thanh tab, góc phải |
| Lịch | `tab-lich` | [`CalendarScreen`](../../ui/src/mobile/CalendarScreen.svelte): "Xem lịch" / "Rà soát & sửa", dải 7 ngày |
| Thêm | `tab-them` | [`MoreScreen`](../../ui/src/mobile/MoreScreen.svelte): Mục tiêu, Lộ trình dài hạn, Nhật ký, Cài đặt |

- Tab đang chọn: `aria-current="page"`, chữ `--chu`, icon nằm trong viên `--nhan`.
- Trang trong "Thêm" là **trang desktop nhúng** trong `.nhung.trang-con`, có nút "← Thêm"
  (`#nut-ve-them`). Vì nhúng, các trang này phải chạy tốt ở bề rộng điện thoại (luật ≤ 900px).
- Màn riêng của điện thoại dùng `BottomSheet` thay hộp thoại; trang desktop nhúng vẫn dùng
  `.o-bat-len` (z 60).
- Toast điện thoại nằm trên thanh tab; khi nút tròn "Ghi chú mới" đang hiện thì nằm trên nút đó. Nó
  không chặn chạm, trừ nút của nó: `showToast(msg, ms, { label, run })` thêm một nút (chỉ điện thoại vẽ), toast sau thay toast trước.

**Khi thêm màn mới cho điện thoại:** nếu dùng thường xuyên → cân nhắc màn riêng trong `ui/src/mobile/`;
nếu ít dùng → thêm vào `MORE_PAGES` (trang desktop nhúng) với `data-id="di-<tên>"`.

## 4. Kéo thả và cách thay thế

Kéo thả **luôn có đường thay thế** bằng chạm và bàn phím. Bảng dưới là hiện trạng:

| Chỗ | Kéo thả | Thay thế |
|---|---|---|
| Ma trận desktop | Nhấn chuột vào thẻ (`.the-viec`, `.manh-nhap`, `.dong-xong`) và kéo ngay, không phải giữ. Bản sao của thẻ (`DragCard`) theo chuột, ô đang nhắm mở chỗ trống | Nút màu `.chuyen-o` (4 ô, có `title` "Chuyển sang …"): hiện khi ≤ 900px **hoặc** khi thẻ có focus bên trong (`:focus-within`) |
| Thứ tự việc trong ô (và cột nhập nhanh) desktop | Kéo lên xuống, các việc khác trượt ra chừa chỗ | `Alt+↑` / `Alt+↓` trên tên việc |
| Thứ tự việc trong ô điện thoại | Giữ việc 0,4 giây rồi kéo, các việc khác trượt ra chừa chỗ | `Alt+↑` / `Alt+↓` trên tên việc |
| Thả vào Quan trọng / Không QT | — | Hỏi hạn chót qua hộp `#o-chon-han` ("Đưa vào ô") |
| Khu đã xong desktop | Kéo lên ô | Nút "↩ Hoàn lại", bỏ tick |
| Việc nhỏ Pomodoro | Kéo dòng `.dong-viec-nho` để sắp thứ tự | Nút ↑ ↓ `.len-xuong`: **chỉ hiện khi ≤ 900px** |
| Ma trận điện thoại | Pointer events: giữ việc 0,4 giây rồi kéo, chip "chờ xếp" kéo được ngay; thả vào chỗ trống trong bảng đang mở, hoặc lên tab ô. Tới mép trái / phải hoặc dừng trên tab khác thì bảng đó mở ra, gần mép trên / dưới thì trang tự cuộn. Bóng kéo `.bong-keo` theo ngón tay | Chạm chip → sheet "Xếp vào ô nào?"; nút ⋯ trên việc → sheet "Chuyển sang ô nào?" |
| Nhập TKB | Thả file/ảnh vào `.vung-tha-file` | Nút "Chọn file" / "Chọn ảnh" |

Quy tắc khi làm kéo thả mới:
- Không dùng HTML5 drag & drop: nó không cho đẩy các dòng khác ra và không chạy trên cảm ứng. Dùng pointer events +
  `setPointerCapture`: trang desktop qua `RowDrag` ([`rowDrag.svelte.ts`](../../ui/src/lib/rowDrag.svelte.ts)) và
  `DragCard`, điện thoại như `TodayScreen`.
- Desktop: chuột đi 4px là kéo; màn cảm ứng thì giữ `HOLD_MS`, còn bố cục ≤ 900px thì chạm là cuộn và dùng nút. Esc hoặc
  thả ngoài các ô → việc về chỗ cũ.
- Điện thoại: giữ `HOLD_MS` rồi mới kéo, không dùng tay nắm; nhúc nhích quá `HOLD_SLOP_PX` là cuộn. Danh sách ngắn, cuộn được
  ở chỗ khác (chip chờ xếp) thì kéo ngay, với `touch-action: none`.
- Chỗ trống là chính dòng đang kéo, nằm trong danh sách ở vị trí sẽ thả (`withDragged`), nên `animate:flip` tự đẩy các dòng khác.
  Vị trí tính từ chiều cao dòng (`slotAt` trong [`reorder.ts`](../../ui/src/lib/reorder.ts)), không dò dòng dưới ngón tay:
  dòng đang trượt sẽ làm thứ tự nhảy qua nhảy lại.
- Sau khi kéo/vuốt thì nuốt cú click kế tiếp trong 400ms
  để không mở nhầm việc.
- Phải có nút/lệnh làm cùng việc, đến được bằng Tab và bằng chạm. Ẩn tay nắm ⋮⋮ trên màn hẹp.
- Vùng thả đang được nhắm: viền/khung nét đứt theo màu đích (mẫu `.tha-vao` trong `TodayScreen`).

## 5. Vuốt chuyển bảng (điện thoại)

`swipeBoard` trong [`moveTask.ts`](../../ui/src/mobile/moveTask.ts): vuốt ngang ≥ 50px
(`SWIPE_MIN_PX`) và độ lệch ngang ≥ 1.5 lần độ lệch dọc thì sang bảng kế (trái → bảng sau).
Thứ tự bảng: Deadline → Quan trọng → Không QT → Nhờ người. Hàng tab ô phía trên (`role="tablist"`) là
cách thay thế bằng chạm. Vuốt dọc vẫn là cuộn trang. Ở ô cuối vuốt tiếp thì sang Pomodoro.

Ngoài khung ma trận, vuốt ngang đổi tab (`swipeRoute` trong [`route.ts`](../../ui/src/mobile/route.ts)). Vùng có cử chỉ
ngang riêng phải mang `data-own-swipe`.

## 6. Chuyển động

Chuyển động ngắn, để chỉ hướng hoặc phản hồi. Nhịp chung nằm ở `:root` trong [`base.css`](../../ui/src/base.css); phần cần JS ở
[`lib/motion.ts`](../../ui/src/lib/motion.ts). Không viết số giây riêng ở chỗ khác.

| Biến | Giá trị | Dùng cho |
|---|---|---|
| `--nhanh` / `FAST_MS` | 0.12s | Rê chuột, bấm, mọi thứ biến mất |
| `--vua` / `NORMAL_MS` | 0.2s | Mọi thứ hiện ra hoặc dời chỗ |
| `--cham` | 0.28s | Tấm trượt điện thoại, gạch ngang việc xong |
| `--em` | `cubic-bezier(.2, .8, .2, 1)` | Vào nhanh, dừng êm |

| Chỗ | Hiệu ứng |
|---|---|
| Nút, `.muc-menu`, thẻ ghi chú | Màu đổi dần; bấm thì co nhẹ (`scale`) |
| Hộp thoại `.o-bat-len` | Mở: mờ dần, nhích lên. Đóng: `out:fadeOut`, hộp co nhẹ |
| Menu ⚙ và menu ảnh ở Ghi chú | Bung ra từ chỗ bấm, mờ dần khi đóng |
| Thông báo nhỏ | `transition:toastMove`: trượt lên rồi xuống |
| Đổi trang desktop | `.trang` mới hiện dần, nhích lên 8px; trang cũ mất ngay |
| Mục đang chọn (menu desktop, tab điện thoại) | Ô nền `::after` trượt từ mục cũ sang (`use:slideChosen`) |
| Đổi tab điện thoại | Màn cũ chạy theo ngón tay, màn mới trượt vào từ phía đó |
| Mở / đóng ghi chú trên điện thoại | Trang soạn vào từ phải; danh sách trở lại từ trái |
| `BottomSheet` | Trượt lên; khi đóng trượt xuống tiếp từ chỗ ngón tay thả |
| Giữ một việc trên điện thoại | Lắc nhẹ một lần (`.nhac-len`) và máy rung; viền đậm vẫn hiện khi tắt chuyển động |
| Kéo một việc (điện thoại, ma trận và việc nhỏ desktop) | Các dòng trượt ra chừa chỗ (`animate:flip`); thả thì bóng kéo trượt vào chỗ trống (`out:glideTo`) |
| Tick `.o-tick`, `.hop` | Dấu ✓ vẽ từ trái sang (`clip-path`) |
| Chữ của việc đã xong | Gạch ngang chạy từ trái sang (`.gach-xong`). Việc ở ma trận đứng lại 0.28s (`seen`) rồi mới rời danh sách |
| Thêm, xoá, đổi thứ tự (ma trận, nhập nhanh, việc nhỏ, ghi chú) | `animate:flip` + `rowIn` / `rowOut`; danh sách trên 40 dòng đổi ngay |
| Thu gọn theo tiêu đề | Mũi tên xoay; chữ mở ra hiện dần |
| `.cong-tac`, vòng và khung chọn Pomodoro | Trượt theo `--vua` |

- Ưu tiên `translate`, `scale`, `opacity`. Không làm chuyển động cho bóng, độ nhoè, chiều cao hay lề.
- Không đặt `translate` cố định lên tổ tiên của phần tử `position: fixed`: nó sẽ bám theo tổ tiên đó.
- Không dùng animation lặp, nhấp nháy, hay chuyển động khi đang gõ. Dài nhất 0.28s.
- `prefers-reduced-motion: reduce` tắt hết: CSS mới nằm trong `@media (prefers-reduced-motion: no-preference)`, `motion.ts` trả về 0ms.
  Ngoại lệ duy nhất, theo yêu cầu của chủ app: khi đang kéo thả trên desktop các dòng vẫn trượt (`dragMs`), vì đó là phản hồi trực tiếp
  cho tay người dùng.
