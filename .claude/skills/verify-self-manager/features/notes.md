# Notes

Markdown notes with live formatting, autosave, sync and a kept copy when two devices edit apart.

## Sub-features

- `note-write` creates a note and formats while typing.
- `note-code` writes a code block.
- `note-fold` folds what is under a heading.
- `note-tick` ticks a box in the text.
- `note-undo` takes changes to the open note, its title included, back and forth, with buttons or keys.
- `note-sync` shows an edit on a paired device, also in a note that is open there.
- `note-both-kept` keeps both texts when two devices edited while apart.
- `note-image` adds a picture by picking or pasting, copies it out and saves it to a file.
- `note-color` gives a note a colour or a theme, shown in the list, the editor, the floating window and the widgets.
- `note-float` keeps one note in a small window on the desktop, also after a restart.
- `note-folder` keeps the notes as `.md` files in a folder on the laptop, both ways.
- `note-widget` shows the note list or one note on the phone's home screen and opens the app on a tapped note.
- `note-delete` removes a note on every paired device.

## How to get to it (user POV)

- Desktop: `Ghi chú` in the sidebar (`[data-id=menu-ghi-chu]`). Phone: the tab `[data-id=tab-ghi-chu]`.
- `[data-id=nut-them-ghi-chu]` opens an empty note, `[data-id=gc-ve]` goes back to the list (phone or a window under 860 px).

## Driving it with playwright-cli

- **Write.** Click `[data-id=nut-them-ghi-chu]`, `type` a title, `press Enter`, `type '# Đi chợ'`, `press Enter`, `type '- [ ] sữa'`, `press Enter`, `type 'trứng'`.
  Result: within a second `[data-id=gc-trang-thai]` reads `Đã lưu`, and `verify.ps1 db "select title, body from note"` returns the plain Markdown with a second `- [ ]` that Enter added.
- **Toolbar.** On a new line `type 'mai'`, click `[data-id=gc-dam]`, then `[data-id=gc-tieu-de]`. Result: the line is stored as `# **mai**`. `gc-o-tick` and `gc-gach-dong` make a box and a list item.
- **Tick.** Click `.nd-o >> nth=1`. Result: `body` has `- [x] trứng`.
- **Undo.** After the tick, click `[data-id=gc-hoan-tac]`, or `press Control+z`. Result: `body` has `- [ ] trứng` again within a second; `[data-id=gc-lam-lai]`, `Control+y` and `Control+Shift+z` bring the tick back. Click `[data-id=gc-ten]`, `press End`, wait a second, `type ' hai'`, `press Control+z`: the old title is back. Open another note: both buttons have `aria-disabled=true` and the keys change nothing.
- **Code.** On an empty line `type "'''"`, `press Enter`, `type 'print("Hello work")'`. Result: `body` has the line between two ```` ``` ```` lines. `[data-id=gc-ma]` does the same and takes the block apart again.
- **Fold.** Click `[data-id=gc-gap] >> nth=0`. Result: its label turns from `Thu gọn mục` to `Mở rộng mục`, the text below leaves the tree and `body` is unchanged.
- **Sync.** Pair a second device ([device-pairing.md](./device-pairing.md)), open the note on both and type on one. Result: the other editor shows it within a few seconds.
- **Both kept.** Cut the phone off (`adb shell svc wifi disable`, `svc data disable`), type on both, wait for `Đã lưu`, then switch the network on.
  Result: both devices list the note and `<title> (bản khác)`; together they hold both texts.
- **Image.** Click `[data-id=gc-anh]`, then `upload <absolute path>`. Result: `.nd-anh img` appears and `verify.ps1 db "select id, length(data) from note_image"` has the row; a large picture is stored under 2.7 million characters.
  `click '.nd-anh >> nth=0' right` opens `[data-id=gc-menu-anh]`; `gc-anh-luu` writes into `<data folder>/Downloads`, `gc-anh-copy` puts a PNG on the Windows clipboard.
  Phone: detach playwright, tap the button with `adb shell input tap`, pick in the system photo sheet. Hold with `adb shell input swipe X Y X Y 1400`; 700 ms must not open the menu. `adb shell input keyevent KEYCODE_PASTE` pastes.
- **Colour.** Click `[data-id=gc-cai-dat]`, `[data-id=gc-mau]`, then `[data-id=gc-mau-night]` (or `yellow`, `sticky`, … or `mac-dinh`); `[data-id=gc-mau-dong]` closes the picker.
  Result: card and editor change at once and `gc-trang-thai` stays `Đã lưu`. `verify.ps1 db "select color, versions, updated_at from note"` shows the id and a new `$.color` stamp, with `$.note` and `updated_at` as before.
  With the note floating too, `getComputedStyle(document.querySelector('.noi')).backgroundColor` in its page follows within a second.
- **Float (desktop).** Open a note, click `[data-id=gc-cai-dat]`, then `[data-id=gc-them-man-hinh]`.
  Result: `tab-list` shows a second page with `?note=<id>`; `tab-select` it to drive it. The title (`gc-ten`) is on the bar, there is no toolbar, and `gc-trang-thai` stays empty unless a picture is being added (`Đang thêm ảnh…`) or saving fails. A click on the title edits it, a drag moves the window. `gc-ghim` toggles always on top, `gc-dong` closes. `verify.ps1 db "select value from app_meta where key='note_windows'"` lists place and pin; after a move it changes within a second.
- **Float after a restart.** Float a note, click `gc-ghim` in it, then `uncheck '[data-id=cd-cong-tac-chay-ngam]'` in Cài đặt. `verify.ps1 stop`, then `start -Data <data folder> -Hidden`.
  Result: `tab-list` has the `?note=<id>` page again with `top=1`, its window is visible and on top, and the main window stays hidden.
  Starting with Windows itself needs a release build ([reminders.md](./reminders.md)).
- **Like paper on the desk.** With one note pinned and one not, press Win+D for real (`keybd_event`), then again.
  Result: `WindowFromPoint` on each note finds the note while the desktop is shown, and the unpinned one loses `WS_EX_TOPMOST` afterwards. Both have `WS_EX_TOOLWINDOW` and no `WS_EX_APPWINDOW`, also after `gc-ghim` on and off, and Alt+Tab does not list them.
  This changes what is on the user's screen for a few seconds; end with the windows back. Never send real mouse or keyboard input while the user is working: it lands in whatever window is in front. Check `WindowFromPoint` first, or drive the note's page over CDP.
- **Folder (desktop).** Use a throwaway folder. Click `[data-id=gc-cai-dat-chung]`, then `[data-id=gc-chon-thu-muc]`. A native folder dialog opens (class `#32770`): set its edit control 1152 to the path and click control 1, only in the window of the verify pid.
  Result: `[data-id=gc-thu-muc]` shows the path and every note is a file. Edit, rename or add a file from the shell and wait 4 s: the open note follows. A folder that already holds `.md` files asks `Thư mục này đã có ghi chú` first; `gc-bo-thu-muc` in the same menu stops using it. Remove a file and wait 7 s: `role=dialog[name="Xóa ghi chú?"]`; `Hủy` writes it back. Rename the folder: `[data-id=gc-loi-thu-muc]` appears and no note is lost.
- **Widgets (phone).** `[data-id=gc-cai-dat]`, then `[data-id=gc-them-man-hinh]` opens the system sheet; tap its add button with `adb shell input tap`. The list widget comes from holding the home screen > Widgets > Self Manager.
  Result: `uiautomator dump` on the home screen reads the rows. A coloured note fills its one-note widget with its colour and shows a dot in the list widget; pick another colour in the app and both redraw within a second. Tap a row, or `＋`, with the app open, in the background and after `adb shell am kill`.
- **Delete.** Click `[data-id=gc-cai-dat]`, then `[data-id=gc-xoa]`, confirm `role=dialog[name="Xóa ghi chú?"] >> role=button[name="Xóa ghi chú"]`.
  Result: the row stays with `deleted_at` set and empty `title` and `body`; the other device closes the note if it was open.

## Gotchas

- Copy and paste use the real Windows clipboard. Save what the owner has there first and put it back.
- An emulator window shares its clipboard with Windows and turns a copied image into empty text on both sides. Start it with `-no-window` for copy and paste steps.
- Type with `type`, not `fill`: the text is a CodeMirror editor (`[data-id=gc-noi-dung]`), and list continuation comes from real key presses.
- Deleting a note with a folder set puts its file in the real Windows recycle bin; remove what the run left there.
- An untouched new note is never stored, so nothing appears in the list until there is text.
- `adb shell input text` types ASCII only.
- Close a floating window from outside with `WM_CLOSE` to that window only: the debug console window belongs to the same process, and closing it kills the app.
- `uiautomator dump` fails while the app itself is in front, because its background keeps moving; use `screencap` or playwright there.
- With the phone keyboard open the tab bar is hidden; close the keyboard before changing tabs.
