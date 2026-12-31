# AI picture reading setup

Two Settings sections that let the Timetable page read a photo of a timetable.
`Đọc ảnh bằng AI` stores the owner's API key, encrypted under a separate 6-digit
AI PIN. `AI có sẵn trên máy` (laptop only) finds AI programs already installed,
such as Claude Code, and uses one of them instead of a key. Whichever is set also
designs the app's look ([theme.md](./theme.md)).

## Sub-features

- `ai-key-save` saves a provider, key and AI PIN; only the last 4 characters stay readable.
- `ai-key-change` replaces the key (`Đổi khóa API`, `[data-id=cd-ai-doi-khoa]`), also with another provider. GLM and Qwen also ask for a region.
- `ai-key-model` changes the model (`[data-id=cd-ai-model]`, `[data-id=cd-ai-luu-model]`) without asking for the PIN.
- `ai-key-wrong-pin` counts a wrong PIN in `Kiểm tra kết nối` without any network call.
- `ai-key-delete` deletes the key (`Quên PIN / Xóa khóa`) and resets the counter.
- `ai-local-scan` lists installed AI programs (`Tìm thấy: …`) and the supported ones not installed.
- `ai-local-choose` picks one (`Dùng AI này`) and stops using it (`Thôi dùng, quay lại khóa API`).

## How to get to it (user POV)

- Choose `Cài đặt` (`[data-id=menu-cai-dat]`), then the section `Đọc ảnh bằng AI` (`[data-id=cd-doc-anh-ai]`) or `AI có sẵn trên máy` (`[data-id=cd-ai-tren-may]`).
- The Timetable page's `Nhập từ ảnh (AI)` card links back with `Mở Cài đặt` (`[data-id=nut-cai-dat-ai]`) when neither is set, or when the key has not reached this device yet.

## Driving it with playwright-cli

Preconditions:

- Fresh instance `a`, doctor all `ok`, welcome dialog closed, Settings open.

- **Save a key.** Run `playwright-cli -s=a click '[data-id=cd-ai-nhap-khoa]'`, then `playwright-cli -s=a select '[data-id=ai-nha-cung-cap]' openai`.
  Fill `[data-id=ai-khoa]` with `sk-test-ABCD1234`, and both `[data-id=ai-pin]` and `[data-id=ai-pin-2]` with `123456`. Then click `[data-id=ai-luu-khoa]`.
  Result: `find "••••1234"` matches.
  `verify.ps1 db "select provider, key_hint, length(wrap) as wl, instr(cast(wrap as text),'ABCD1234')>0 as plain, deleted_at from ai_key"` returns `openai`, `1234`, `wl` > 0, `plain: 0`, `deleted_at: null`.
- **Model.** Fill `[data-id=cd-ai-model]` with `gpt-test-model` and click `[data-id=cd-ai-luu-model]`. `select model from ai_key` returns it.
- **Wrong PIN.** Click `[data-id=cd-ai-thu]`, fill `[data-id=o-thu-ai-pin]` with `000000`, and click `[data-id=o-thu-ai-gui]`.
  Result: the dialog says `Sai mã PIN AI. Còn 9 lần thử, …`, and `verify.ps1 db "select failures from ai_attempt"` returns `1`.
  Close it with `playwright-cli -s=a click 'role=dialog[name="Kiểm tra kết nối AI"] >> role=button[name="Đóng"]'`.
- **Change key and region.** Click `[data-id=cd-ai-doi-khoa]`, select `glm` in `[data-id=ai-nha-cung-cap]` and `cn` in `[data-id=ai-khu-vuc]`, fill a made-up key and both PINs, and click `[data-id=ai-luu-khoa]`. Then select `intl` in `[data-id=cd-ai-khu-vuc]` and click `[data-id=cd-ai-luu-model]`.
  Result: `select provider, key_hint, region, deleted_at is not null as gone from ai_key` returns `openai` with `key_hint: null`, `gone: 1`, and `glm` with the new hint, `region: "intl"`, `gone: 0`.
- **Delete.** Click `[data-id=cd-ai-xoa-khoa]`, then `playwright-cli -s=a click 'role=dialog[name="Xóa khóa API?"] >> role=button[name="Xóa khóa"]'`.
  Result: `Chưa có khóa API` shows. `select key_hint, wrap is null as wiped, deleted_at is not null as gone from ai_key` returns `null`, `1`, `1` for every row, and `ai_attempt.failures` is `0`.
- **Scan.** Click `[data-id=cd-ai-quet]` and wait until it reads `Quét AI trên máy` again.
  Result: on this laptop, `[data-id=cd-ai-claude]` reads `Tìm thấy: Claude Code`, followed by `Cũng hỗ trợ (chưa cài trên máy): Gemini CLI, …`.
- **Choose.** Click `[data-id=cd-ai-chon-claude]`.
  Result: `Đang dùng: Claude Code`, and `verify.ps1 db "select value from app_meta where key='ai_agent'"` returns `claude`.
  On the Timetable import screen (route in [timetable-import.md](./timetable-import.md)), `[data-id=nhap-anh-ai-may]` reads `Đọc bằng Claude Code trên máy này`.
- **Stop using.** Back in Settings, click `[data-id=cd-ai-bo-chon]`. The same query returns an empty string and `Chưa chọn AI trên máy` shows. The `cd-ai-chon-*` buttons are back at once if the scan is still on screen; after leaving Settings they need a new `Quét AI trên máy`.
- **Proof.** Snapshot both sections into `target/verify-evidence/ai-reading/` and save the `ai_key`, `ai_attempt` and `app_meta` rows.

## Gotchas

- A correct PIN in `Kiểm tra kết nối` sends a real request to the provider, and reading a photo runs the real AI. Both need a real key or a signed-in program and the network. Do not use the owner's key in a verify run; prove the offline paths above.
- The key dialog (`o-khoa-ai`) and the test dialog (`o-thu-ai`) do not close on Escape. Use their `Đóng` or `Hủy` buttons, or the next click fails with "intercepts pointer events". The delete confirm `Xóa khóa API?` is the shared confirm dialog and does close on Escape.
- From the 5th wrong AI PIN a wait starts (30 s, doubling); the 10th wrong PIN deletes the key on every paired device. Stay at one or two wrong tries.
- The scan looks on PATH and also in `%USERPROFILE%\.local\bin` and `%APPDATA%\npm`. Claude Code is listed without being started; any other installed agent is started for a handshake, so the scan can take several seconds or show a red note if that program needs a sign-in. Choosing an agent checks it again (`Đang kiểm tra...`).
- The scan result depends on what is installed. If `cd-ai-claude` is missing, the machine has no `claude` install. `cd-ai-khong-thay` shows only when no supported program at all is installed. Report that, do not fake it.
- `AI có sẵn trên máy` is hidden on phones.
