---
summary: Đọc ảnh chụp thời khoá biểu bằng AI — khoá API của người dùng (khoá bằng PIN AI riêng, đồng bộ đã mã hoá) hoặc chương trình AI đã cài trên laptop; ảnh được thu nhỏ, bỏ metadata, câu trả lời được kiểm tra như dữ liệu ngoài.
code: [crates/core/src/ai/mod.rs, crates/core/src/ai/providers.rs, crates/core/src/ai/picture.rs, crates/core/src/ai/rows.rs, crates/core/src/ai/agents.rs, crates/app/src/agents.rs, ui/src/components/AiSettings.svelte, ui/src/components/LocalAiSettings.svelte, ui/src/pages/TimetablePage.svelte]
tables: [ai_key, ai_attempt, app_meta]
related: [timetable.md, timetable-import.md, settings.md, sync-pairing.md, backup.md, diary.md]
---
# Đọc ảnh bằng AI

## Mục đích

Cho phép biến **ảnh chụp** thời khoá biểu (hoặc PDF scan đã chụp lại) thành lịch để rà soát. Có hai đường:
1. **Khoá API** của người dùng với một nhà cung cấp (Settings "Đọc ảnh bằng AI") — chạy được cả Windows và Android.
2. **AI có sẵn trên máy** (Settings "AI có sẵn trên máy") — chỉ laptop Windows, dùng chương trình như Claude Code đã
   cài và đã đăng nhập, không cần khoá.

AI chỉ chạy khi người dùng bấm; chỉ ảnh được gửi đi; **không bao giờ đọc nhật ký**.

## Hành vi

**Lưu khoá** (Settings → `cd-doc-anh-ai`, [`AiSettings`](../../../ui/src/components/AiSettings.svelte)):
1. Chưa có khoá: "Chưa có khóa API" + "Nhập khóa API" (`cd-ai-nhap-khoa`).
2. Hộp `o-khoa-ai` "Nhập khóa API cho AI": Nhà cung cấp (mặc định Groq, hoặc nhà cung cấp đang dùng), "Khu vực máy chủ"
   (chỉ GLM, Qwen), "Model (cần đọc được ảnh)" (điền sẵn model mặc định khi đổi nhà cung cấp), "Khóa API" (ô mật khẩu),
   "Mã PIN AI (6 số, khác PIN nhật ký cũng được)", "Nhập lại mã PIN AI".
3. UI kiểm: khoá trống → "Hãy dán khóa API"; PIN không đủ 6 số → "Mã PIN AI phải gồm 6 chữ số";
   hai PIN khác → "Hai lần nhập PIN không khớp". Xoá khoá/PIN khỏi ô **trước** khi gọi `ai.save`.
4. Thành công: toast "Đã lưu khóa API, đã khóa bằng mã PIN AI"; thẻ hiện tên nhà cung cấp và "Khóa: ••••{4 ký tự cuối}" (`cd-ai-goi-y-khoa`).
5. Đổi model/khu vực: ô `cd-ai-model` (+ `cd-ai-khu-vuc`) và "Lưu" → `ai.update`, không cần PIN → "Đã lưu model".
6. "Kiểm tra kết nối" (`cd-ai-thu`) mở `o-thu-ai`, nhập PIN → `ai.test` gửi câu hỏi ngắn không kèm ảnh → "Kết nối tốt, AI đã trả lời".
7. "Đổi khóa API" mở lại hộp nhập; "Quên PIN / Xóa khóa" hỏi "Xóa khóa API?" ("Khóa API sẽ bị xóa trên máy này và mọi máy đã ghép…",
   nút "Xóa khóa") → `ai.forget` → "Đã xóa khóa API".
8. Có khoá nhưng máy này chưa có bí mật thiết bị (`usable_here = false`): dòng đỏ "Máy này chưa nhận được khóa từ máy đã ghép…".

**AI có sẵn trên máy** ([`LocalAiSettings`](../../../ui/src/components/LocalAiSettings.svelte), chỉ hiện khi `agents_here`):
1. "Quét AI trên máy" (`cd-ai-quet`, khi chạy: "Đang quét...") → `ai.agents`.
2. Mỗi chương trình đã cài: "Tìm thấy: {tên}" (`cd-ai-{id}`), dòng đỏ lý do nếu không dùng được, nút "Dùng AI này"
   (`cd-ai-chon-{id}`, khi kiểm: "Đang kiểm tra...") hoặc "✓ Đang dùng". Không thấy gì: "Không tìm thấy AI nào trên máy. Hỗ trợ: …".
   Có thêm "Cũng hỗ trợ (chưa cài trên máy): …".
3. Chọn → `ai.chooseAgent {id}` → toast "Sẽ dùng {tên} để đọc ảnh và thiết kế giao diện"; tiêu đề "Đang dùng: {tên}".
   "Thôi dùng, quay lại khóa API" (`cd-ai-bo-chon`) → `ai.chooseAgent {id: null}` → "Đã thôi dùng AI trên máy".
   Cả hai phát `data_changed`, nên phần thiết kế giao diện đang mở nhận ngay.

**Đọc ảnh** (TKB bước 1, thẻ `nhap-anh`):
1. Sẵn sàng khi (có khoá **và** `usable_here`) **hoặc** (máy hỗ trợ AI cài sẵn **và** đã chọn một chương trình).
   Đã chọn chương trình thì hiện "Đọc bằng {tên} trên máy này" (`nhap-anh-ai-may`) và **ưu tiên chương trình** hơn khoá.
2. Chưa sẵn sàng: "Cần nhập khóa API trong Cài đặt → Đọc ảnh bằng AI" (+ ", hoặc chọn AI có sẵn trên máy" trên laptop), hoặc
   "Máy này chưa nhận được khóa API từ máy đã ghép…"; nút "Mở Cài đặt".
3. Kéo ảnh vào "Kéo ảnh vào đây" (`aria-label="Thả ảnh vào đây"`) hoặc "Chọn ảnh" (`nut-chon-anh`, lọc png/jpg/jpeg;
   khi chạy: "AI đang đọc...").
4. Dùng khoá: hộp `o-pin-ai` "Nhập mã PIN AI" ("Ảnh sẽ được thu nhỏ, bỏ thông tin vị trí/máy chụp, rồi gửi tới AI đã chọn. Chỉ ảnh này được gửi.")
   → "Đọc ảnh" → `timetable.importAi {source, pin}`. PIN sai định dạng → "Mã PIN AI gồm 6 chữ số" (UI).
   Dùng chương trình: `timetable.importAgent {source}`, không hỏi PIN.
5. Kết quả đi chung đường lưu với nhập file ([timetable-import.md](timetable-import.md) bước 4–6): lịch mới chưa kích hoạt, sang bước rà soát.

## Quy tắc

- **BR-AI-01 Nhà cung cấp và địa chỉ cố định** ([`providers.rs`](../../../crates/core/src/ai/providers.rs)). URL chỉ lấy từ bảng
  trong code; vùng lạ bị từ chối, không chữ nào người dùng gõ hay máy khác gửi thành một phần URL; client HTTPS kiểm lại danh sách
  trước khi kết nối (`is_allowed_url`).

  | id | Nhãn | Model mặc định | Vùng |
  |---|---|---|---|
  | `claude` | Claude (Anthropic) | `claude-opus-5-5` | — |
  | `openai` | OpenAI | `gpt-5.4-mini` | — |
  | `gemini` | Gemini (Google) | `gemini-3-flash-preview` | — (endpoint tương thích OpenAI) |
  | `deepseek` | DeepSeek | `deepseek-flash` | — |
  | `glm` | GLM (Zhipu) | `glm-4.6v` | `intl` Quốc tế (api.z.ai), `cn` Trung Quốc |
  | `qwen` | Qwen (Alibaba) | `qwen3-vl-plus` | `intl` Singapore, `us` Virginia, `cn` Bắc Kinh |
  | `groq` | Groq | `qwen/qwen3.6-27b` | — |

  Claude dùng Messages API (`x-api-key`, `anthropic-version`, `max_tokens 16000`; model đời mới thêm `effort: low` và fallback phía máy chủ);
  các bên khác dùng chat completions với `Authorization: Bearer`. Ảnh gửi dạng JPEG base64.
- **BR-AI-02 Kiểm tra đầu vào.** Khoá: 8–400 ký tự ASCII nhìn thấy được. Model: 1–100 ký tự `A–Z a–z 0–9 - . _ / : @`; trống → model mặc định.
  Vùng: bỏ trống → vùng đầu tiên; nhà cung cấp một vùng thì lưu NULL. PIN AI: đúng 6 chữ số.
- **BR-AI-03 Niêm phong khoá** ([`ai_save`](../../../crates/core/src/ai/mod.rs)). Mỗi lần lưu: sinh bí mật thiết bị 32 byte (lưu
  OS keystore tên `ai_secret:{id}`) và salt 16 byte; khoá mã = Argon2id(PIN, salt, secret = bí mật thiết bị, m = 64 MiB, t = 3, p = 1);
  khoá API được mã bằng XChaCha20-Poly1305 với AAD `ai|{id}|{provider}`. Chỉ lưu `key_hint` = 4 ký tự cuối.
  Lưu khoá mới xoá mọi khoá cũ (tombstone, xoá `wrap`/`kdf`/`key_hint`, xoá bí mật thiết bị) và đặt lại bộ đếm sai PIN.
  Chỉ một khoá dùng: dòng còn sống mới nhất.
- **BR-AI-04 Đồng bộ khoá.** Dòng `ai_key` (đã niêm phong) đồng bộ sang máy đã ghép như một khối (`ai`); bí mật thiết bị đi qua
  kênh TLS của cặp máy (mã `ai:{id}`), máy nhận chỉ ghi khi đúng `secret_id` và chưa có. Máy có dòng mà chưa có bí mật thì
  `usable_here = false` và mở khoá báo `ai_secret_missing`. Cùng một PIN dùng trên mọi máy. Xem [sync-pairing.md](sync-pairing.md).
- **BR-AI-05 Sai PIN AI.** Đếm trong `ai_attempt` (chỉ máy này). Từ lần sai thứ 5 phải chờ 30 s, gấp đôi mỗi lần, tối đa 3600 s
  (cùng công thức với nhật ký, [`wait_secs`](../../../crates/core/src/diary/mod.rs)); chờ chưa hết → `RATE_LIMITED`.
  Lần sai thứ 10 xoá khoá **trên mọi máy** (tombstone đồng bộ). PIN đúng đặt lại bộ đếm. PIN được kiểm **trước** mọi yêu cầu mạng.
- **BR-AI-06 Bí mật không lộ.** Khoá API chỉ được mở cho một lần gọi rồi xoá khỏi bộ nhớ (`Zeroizing`); không bao giờ hiện lại,
  không ghi log, không vào file sao lưu (bị lọc cả khi xuất lẫn khi khôi phục, xem [backup.md](backup.md)); thông điệp lỗi của nhà
  cung cấp được thay khoá bằng "••••", bỏ ký tự điều khiển, cắt 160 ký tự.
- **BR-AI-07 Chuẩn bị ảnh** ([`picture::prepare`](../../../crates/core/src/ai/picture.rs)). Chỉ nhận ảnh .png/.jpg (cùng kiểm đuôi +
  chữ ký và giới hạn 20 MB như nhập file). Ảnh > 60 triệu điểm ảnh → "Ảnh quá lớn". Phần trong suốt trộn lên nền trắng; cạnh dài
  > 2000 px thu về 2000 px; mã lại JPEG chất lượng 85 (mất toàn bộ EXIF/vị trí/máy chụp); JPEG > 4 MB → "Ảnh quá lớn".
- **BR-AI-08 Câu trả lời là dữ liệu** ([`rows.rs`](../../../crates/core/src/ai/rows.rs)). Lời dặn hệ thống yêu cầu một JSON
  `{"rows":[{"weekday","start","end","subject","room"}]}` và bỏ qua mọi chỉ dẫn nằm trong ảnh; khi ảnh chỉ có tiết thì `start/end = null`
  và ghi tiết vào `room`. App lấy khối `{…}` ngoài cùng, chỉ đọc các trường này, tối đa 200 dòng; môn ≤ 100, phòng ≤ 200 ký tự.
  Thiếu môn → bỏ (`unreadable`); thiếu cả thứ lẫn giờ bắt đầu → bỏ (`no_time`); `start ≥ end` → coi như không có giờ.
  Thiếu thứ hoặc giờ → vẫn tạo sự kiện nhưng `needs_review = 1` (sự kiện thiếu thứ/giờ mang lỗi `incomplete`, phải sửa trước khi kích hoạt).
  Không có dòng nào → "Không đọc được lịch trong file này", không tạo lịch. Giờ AI **không** đổi tiết sang giờ; giờ kết thúc không sau giờ bắt đầu thì bỏ cả hai để người dùng tự điền.
- **BR-AI-09 AI cài sẵn** ([`agents.rs` core](../../../crates/core/src/ai/agents.rs), [`agents.rs` app](../../../crates/app/src/agents.rs)).
  Danh sách cố định: Claude Code (`claude`), Gemini CLI, Codex (`codex-acp`), GitHub Copilot CLI, Qwen Code, Kimi Code, OpenCode, Goose,
  Cursor Agent, Mistral Vibe (`vibe-acp`). Chỉ tìm `.exe`/`.cmd` trong `PATH`, `%USERPROFILE%\.local\bin`, `%APPDATA%\npm`; không tải,
  không cài. Mỗi lần chạy: thư mục trống mới `%TEMP%\self-manager-ai-{uuid}` (xoá khi xong nếu còn trống), không cửa sổ, bỏ stderr.
  Claude Code chạy headless `-p … --tools "" --strict-mcp-config --restricted --permission-prompts none --no-session-persistence`;
  app dừng nếu `init` báo có tool/MCP hoặc AI gọi tool. Các chương trình khác qua ACP: mọi yêu cầu quyền bị từ chối, mọi `tool_call` dừng lượt chạy,
  chỉ dùng chương trình báo đọc được ảnh. Thời gian chờ: 30 s khởi động, 240 s đọc; câu trả lời ≤ 200 000 byte.
  Chọn chương trình phải qua bước kiểm đọc ảnh; lựa chọn lưu `app_meta.ai_agent` (**chỉ máy này**, không đồng bộ). Android không có.
- **BR-AI-10 Riêng tư.** Không có đường nào đưa nhật ký, tên việc hay dữ liệu khác vào yêu cầu AI; chỉ ảnh đã xử lý và lời dặn cố định.

## Trạng thái & lỗi

`AiStatus`: `configured`, `provider`, `region`, `model`, `key_hint`, `usable_here`, `retry_after_s`, `tries_left` (10 − số lần sai),
`providers` (danh mục), `agents_here`, `agent`, `agent_name`.

| Mã / reason | Thông điệp |
|---|---|
| `VALIDATION` / `invalid_ai_provider`, `invalid_ai_region`, `invalid_ai_model`, `invalid_api_key`, `invalid_pin` | "Nhà cung cấp không hợp lệ", "Khu vực không hợp lệ", "Tên model không hợp lệ", "Khóa API không hợp lệ", "Mã PIN phải gồm 6 chữ số" |
| `CONFLICT` / `ai_not_set_up` | "Chưa có khóa API cho AI. Hãy nhập trong Cài đặt → Đọc ảnh bằng AI." |
| `CONFLICT` / `ai_secret_missing` | "Máy này chưa nhận được khóa từ máy đã ghép. Hãy đồng bộ lại, hoặc nhập lại khóa API." |
| `AUTH_FAILED` / `wrong_pin` (`count` = lượt còn) | "Sai mã PIN AI. Còn n lần thử, hết lượt thì khóa API bị xóa." |
| `AUTH_FAILED` / `ai_key_wiped` | "Sai mã PIN 10 lần nên khóa API đã bị xóa trên mọi máy. Hãy nhập lại khóa mới." |
| `RATE_LIMITED` / `rate_limited` | "Thử sai quá nhiều lần, vui lòng đợi n giây" |
| `NETWORK` / `ai_key_rejected` (401/403), `ai_quota` (429), `ai_bad_request` (400/404/422), `ai_server_error` | "Nhà cung cấp AI từ chối khóa API", "Khóa API đã hết lượt hoặc gọi quá nhanh, thử lại sau", "Nhà cung cấp AI không nhận yêu cầu, kiểm tra tên model", "Máy chủ AI đang lỗi, thử lại sau" (kèm "(lời nhà cung cấp)") |
| `NETWORK` / `ai_bad_answer`, `ai_empty_answer`, `ai_refused` | "AI trả lời sai định dạng, hãy thử lại" / "Câu trả lời của AI không đọc được", "AI không trả lời gì", "AI từ chối đọc ảnh này" |
| `UNSUPPORTED` / `unsupported_type`, `image_too_large`, `file_damaged` | "AI chỉ đọc ảnh .png hoặc .jpg", "Ảnh quá lớn", "File bị hỏng hoặc không đúng định dạng" |
| `CONFLICT` / `agent_not_chosen` | "Chưa chọn AI có sẵn trên máy trong Cài đặt" |
| `UNSUPPORTED` / `agents_unavailable`, `agent_no_images` | "Chỉ máy tính mới dùng được AI cài sẵn", "AI này không đọc được ảnh" |
| `NOT_FOUND` / `agent_missing`; `VALIDATION` / `unknown_agent` | "Không thấy {tên} trên máy này nữa"; "Không biết AI này" |
| `CONFLICT` / `agent_used_tool` | "AI trên máy định dùng công cụ nên đã bị dừng" |
| `AUTH_FAILED` / `agent_login` | "AI trên máy chưa đăng nhập. Mở chương trình đó, đăng nhập rồi thử lại" |
| `NETWORK` / `agent_timeout`, `agent_closed`, `agent_stopped`, `agent_bad_answer`, `agent_failed` | "AI trên máy trả lời quá lâu", "AI trên máy đã tắt giữa chừng", "AI trên máy dừng giữa chừng, hãy thử lại", "AI trên máy trả lời không đúng chuẩn", "AI trên máy báo lỗi: …" / "Claude Code báo lỗi: …. Mở Claude Code kiểm tra đăng nhập rồi thử lại." |
| `IO` / `agent_folder`, `agent_start_failed`, `agent_too_long` | "Không tạo được thư mục tạm cho AI", "Không chạy được chương trình AI trên máy", "AI trên máy trả lời quá dài" |

## Dữ liệu

- `ai_key` ([`0002_ai.sql`](../../../migrations/0002_ai.sql)): cột đồng bộ chung + `provider`, `region`, `model`, `key_hint`,
  `wrap` (nonce + ciphertext), `kdf` (JSON: `m`, `t`, `p`, `salt` base64, `secret_id` = 8 byte đầu SHA-256 của bí mật, hex). Đồng bộ, không sao lưu.
- `ai_attempt` (một dòng `id = 1`: `failures`, `last_failure_at`): chỉ máy này.
- OS keystore: `ai_secret:{id}`. `app_meta.ai_agent`: id chương trình đã chọn ("" = không).
- Nhập ảnh ghi `timetable`, `category`, `event` như [timetable-import.md](timetable-import.md).

## Commands

`ai.status`, `ai.save {provider, region?, model?, api_key, pin}`, `ai.update {model, region?}`, `ai.test {pin}`, `ai.forget`,
`ai.agents` → `{supported_here, agents[{id, name, installed, usable, note}], chosen}`, `ai.chooseAgent {id | null}`,
`timetable.importAi {source, pin}`, `timetable.importAgent {source}`. Lưu/đổi/xoá khoá phát `data_changed(settings)`.

## Giao diện

Settings: `cd-doc-anh-ai`, `cd-ai-nhap-khoa`, `cd-ai-goi-y-khoa`, `cd-ai-thu`, `cd-ai-khu-vuc`, `cd-ai-model`, `cd-ai-luu-model`,
`cd-ai-doi-khoa`, `cd-ai-xoa-khoa`; hộp `o-khoa-ai` (`ai-nha-cung-cap`, `ai-khu-vuc`, `ai-model`, `ai-khoa`, `ai-pin`, `ai-pin-2`, `ai-luu-khoa`),
`o-thu-ai` (`o-thu-ai-pin`, `o-thu-ai-gui`). AI cài sẵn: `cd-ai-tren-may`, `cd-ai-dang-dung`, `cd-ai-quet`, `cd-ai-danh-sach`,
`cd-ai-{id}`, `cd-ai-chon-{id}`, `cd-ai-khong-thay`, `cd-ai-bo-chon`. TKB: `nhap-anh`, `nut-chon-anh`, `o-pin-ai` (`o-pin-ai-o`, `o-pin-ai-gui`).
Các hộp AI không đóng bằng Escape. Điện thoại: không có mục "AI có sẵn trên máy".

## Kiểm thử

- [`ai.rs`](../../../crates/core/tests/ai.rs): `picture_becomes_a_timetable_to_review`, `key_is_sealed_and_never_shown`,
  `five_free_tries_then_waits_then_ten_wipe_the_key`, `right_pin_resets_the_count_and_errors_hide_the_key`, `forget_and_backup_leave_no_key_behind`.
- [`ai_agents.rs`](../../../crates/core/tests/ai_agents.rs): quét, Claude Code không tool, ACP từ chối quyền, tool call bị dừng, chương trình không đọc ảnh/đã gỡ, điện thoại không có.
- [`import_files.rs`](../../../crates/app/tests/import_files.rs) `ac_29_no_table_creates_nothing`; [`real_agent.rs`](../../../crates/app/tests/real_agent.rs) (chạy chương trình thật, cần cài sẵn).
- Unit trong `providers.rs`, `rows.rs`, `picture.rs`. UI: [`pages.test.ts`](../../../ui/src/tests/pages.test.ts) "AI image reading".
- App thật: [verify ai-reading](../../../.claude/skills/verify-self-manager/features/ai-reading.md).

## Ghi chú

- Android: ảnh chọn bằng hộp thoại hệ thống được đưa thẳng tới `read_source` (đọc bằng `tokio::fs`); code không xử lý URI `content://`
  như [`errors.rs`](../../../crates/app/src/errors.rs) làm cho báo cáo lỗi — cần kiểm chứng trên máy thật.
- Lệch spec gốc:
  - Spec gốc xếp AI vào "Later" và ghi "khoá không bao giờ được đồng bộ hay sao lưu". Code có AI, **không sao lưu** khoá nhưng **có đồng bộ**
    bản đã niêm phong + bí mật thiết bị qua kênh ghép máy, mở bằng PIN AI riêng.
  - UC-08 nói ảnh được phân tích trên máy (OCR); code gửi ảnh cho AI (cần mạng, người dùng chọn).
