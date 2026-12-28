# Own look (theme)

The user designs the app's colours, background, font, shapes, icons and decorations with an AI,
a sample or by hand. A design is previewed first; the app changes only after `Áp dụng`. Laptop
and phone each have their own look.

## Sub-features

- `theme-sample` previews and applies a sample (`Mộng mơ`, `Hacker`, `Tối giản`, `Đêm yên`).
- `theme-both` applies one design to laptop and phone (`[data-id=cd-gd-ca-hai]`); `[data-id=cd-gd-huy]` drops the draft.
- `theme-ai` designs from a description, then refines it (`✨ Làm lại`).
- `theme-manual` changes single values under `Chỉnh tay`.
- `theme-image` uploads a picture and uses it as background or decoration.
- `theme-version` goes back to an earlier look; `theme-file` imports a file.
- `theme-reset` returns to the default with the button or Ctrl+Alt+0.

## How to get to it (user POV)

- Cài đặt (`[data-id=menu-cai-dat]`), section `[data-id=cd-giao-dien]`, then `[data-id=cd-giao-dien-laptop]` or `[data-id=cd-giao-dien-phone]`.
- Phone layout: Thêm → Cài đặt (`[data-id=tab-them]`, `[data-id=di-cai-dat]`).

## Driving it with playwright-cli

Preconditions: fresh instance `a`, doctor all `ok`, welcome dialog closed, studio open for the laptop.

- **Sample.** Click `'[data-id=cd-gd-mau] >> nth=1'` (Hacker).
  Result: `[data-id=cd-giao-dien-xem-truoc]` appears and `getComputedStyle(document.body).backgroundColor` is still `rgb(255, 251, 242)`.
  Click `[data-id=cd-gd-ap-dung]`. The colour becomes `rgb(5, 10, 7)` and
  `verify.ps1 db "select id, json_extract(value,'$.meta.name') n from setting where id like 'theme%'"` returns `theme_laptop`, `Hacker`.
- **AI on this computer.** In `[data-id=cd-ai-tren-may]` click `Quét AI trên máy`, then the button of an AI. An open studio gets `[data-id=cd-gd-thiet-ke]` by itself. In the studio fill `[data-id=cd-gd-mo-ta]` and click `[data-id=cd-gd-thiet-ke]`.
  Result: the preview's `aria-label` carries the new name, or `[data-id=cd-gd-loi]` says why not. This is a real request to the AI the user is signed in to.
- **Picture.** Click `'label:has([data-id=cd-gd-them-anh])'`, then `playwright-cli -s=a upload <file>`. Open `[data-id=cd-gd-mo-chinh-tay]` and `select '[data-id=cd-gd-nen]' image`.
  Result: the preview shows the picture. An SVG is refused in `[data-id=cd-gd-loi]`.
- **Cancel and both.** `[data-id=cd-gd-huy]` drops a preview. With a sample in preview, `[data-id=cd-gd-ca-hai]` and then `[data-id=cd-gd-ap-dung]` stores it as `theme_laptop` and `theme_phone`.
- **Delete a picture.** Click `'[data-id=cd-gd-anh] .anh-xoa >> nth=0'`, then `'[data-id=o-xac-nhan] .o-bat-len-cuoi button.nut'`. The picture is gone and its `theme_image:*` row holds `null`.
- **Reset.** Run `playwright-cli -s=a press Control+Alt+0` on any page.
  Result: toast `Đã khôi phục giao diện mặc định`, and `document.documentElement` has no inline style left.
- **Earlier look.** Open `[data-id=cd-gd-mo-phien-ban]` and click a `[data-id=cd-gd-dung-lai]`. The look returns at once, without `Áp dụng`.
- **Import.** Click `'label:has([data-id=cd-gd-nhap])'`, then `upload` a `{"self_manager_theme":1,"theme":{…},"images":[]}` file.
  Result: only a preview. A theme with a wrong value shows `File giao diện không hợp lệ: …` and changes nothing.
- **Proof.** Screenshots of the studio and of two pages, plus the DB rows, in `target/verify-evidence/theme/`.

## On Android

- The clock and battery icons turn light on a dark look and dark on a light one, whatever `adb shell cmd uimode night yes|no` says. Prove with `screencap`, also after `am force-stop` and a new start.
- `playwright-cli` catches the file chooser. To see Android's own picker, `detach` and tap `Thêm ảnh`, `Nhập từ file` or `Xuất ra file` with `adb shell input tap` (centres from `uiautomator dump`). `Xuất ra file` can be driven this way.

## Gotchas

- Answer every file chooser with the CLI's `click` and `upload`. Setting files inside `run-code` leaves the chooser open and the script never returns.
- `cd-gd-nen` and `cd-gd-nhap` are in the page before their sections open, but cannot be used: click `cd-gd-mo-chinh-tay` or `cd-gd-mo-phien-ban` first.
- The `[data-id=cd-giao-dien-khoi-phuc]` button resets one device's look; Ctrl+Alt+0 works from any page.
- `Xuất ra file` opens a native save dialog that CDP cannot drive.
- After a reset the `theme_laptop` row stays with the value `null`.
- The page decides laptop or phone from the shell on screen, so set `sm-mobile` and reload before judging the phone look.
- Element screenshots of the studio show the sticky header over it. That is the scroll capture, not a defect.
