<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '../lib/api';
  import { formatDdMmYyyy, toLocalInputDate, toLocalInputTime } from '../lib/format';
  import { defaultTheme, loadPicture, loadTheme, pictures, themeState } from '../lib/theme.svelte';
  import { askConfirm, showToast } from '../lib/uiState.svelte';
  import type { AiStatus, Look, Theme, ThemeDevice, ThemeImage, ThemeState } from '../lib/types';
  import ThemePickers from './ThemePickers.svelte';
  import ThemePreview from './ThemePreview.svelte';

  const MAX_BYTES = 5 * 1024 * 1024;
  const MAX_SENT = 4;
  const NAME: Record<ThemeDevice, string> = { laptop: 'laptop', phone: 'điện thoại' };

  let device = $state<ThemeDevice | null>(null);
  let saved = $state<ThemeState>({ look: null, versions: [] });
  let presets = $state<Look[]>([]);
  let images = $state<ThemeImage[]>([]);
  let ai = $state<AiStatus | null>(null);

  let draft = $state<Look | null>(null);
  let both = $state(false);
  let wish = $state('');
  let sent = $state<string[]>([]);
  let pin = $state('');
  let designing = $state(false);
  let saving = $state(false);
  let err = $state('');
  /** Answers for a design the user has left are dropped. */
  let turn = 0;

  let route = $derived<'agent' | 'key' | null>(!ai ? null : ai.agent ? 'agent' : ai.configured && ai.usable_here ? 'key' : null);
  let editing = $derived<Theme>(draft?.theme ?? saved.look?.theme ?? defaultTheme(device ?? 'laptop'));

  async function refresh() {
    if (!device) return;
    const [s, i, a] = await Promise.all([api.themeGet(device), api.themeImages(), api.aiStatus()]);
    saved = s;
    images = i.images;
    ai = a;
    sent = sent.filter((id) => images.some((x) => x.id === id));
    images.forEach((x) => void loadPicture(x.id));
  }

  onMount(() => {
    let unlisten: (() => void) | null = null;
    api.onEvent('data_changed', () => void refresh().catch(() => {})).then((u) => (unlisten = u));
    return () => unlisten?.();
  });

  async function open(d: ThemeDevice) {
    turn++;
    device = d;
    draft = null;
    both = false;
    err = '';
    try {
      presets = (await api.themePresets(d)).looks;
      await refresh();
    } catch (e) {
      err = errorMessage(e);
    }
  }

  function cancel() {
    turn++;
    designing = false;
    draft = null;
    err = '';
  }

  async function design() {
    if (!device) return;
    err = '';
    if (!wish.trim()) {
      err = 'Hãy tả giao diện bạn muốn';
      return;
    }
    if (route === 'key' && !/^\d{6}$/.test(pin)) {
      err = 'Nhập đủ mã PIN AI 6 số';
      return;
    }
    const mine = ++turn;
    const usedPin = pin;
    pin = '';
    designing = true;
    try {
      const look = await api.themeDesign({
        device,
        wish: wish.trim(),
        images: $state.snapshot(sent),
        ...(draft ? { current: $state.snapshot(draft.theme) } : {}),
        ...(route === 'key' ? { pin: usedPin } : {})
      });
      if (mine !== turn) return;
      draft = look;
      wish = '';
    } catch (e) {
      if (mine === turn) err = errorMessage(e);
    } finally {
      if (mine === turn) designing = false;
    }
  }

  /** Whatever the pickers send is checked by the core before it shows. */
  async function change(theme: Theme) {
    if (!device) return;
    const mine = ++turn;
    err = '';
    try {
      const look = await api.themeCheck(device, theme);
      if (mine === turn) draft = look;
    } catch (e) {
      if (mine === turn) err = errorMessage(e);
    }
  }

  async function run(work: () => Promise<unknown>, done: string) {
    saving = true;
    err = '';
    try {
      await work();
      await Promise.all([loadTheme(), refresh()]);
      showToast(done);
    } catch (e) {
      err = errorMessage(e);
      if (!device) showToast(err);
    } finally {
      saving = false;
    }
  }

  function apply() {
    if (!device || !draft) return;
    const theme = $state.snapshot(draft.theme);
    const devices: ThemeDevice[] = both ? ['laptop', 'phone'] : [device];
    void run(async () => {
      await api.themeApply(devices, theme);
      draft = null;
    }, both ? 'Đã áp dụng cho laptop và điện thoại' : `Đã áp dụng cho ${NAME[device]}`);
  }

  function reset() {
    const d = device ?? themeState.device;
    turn++;
    draft = null;
    void run(() => api.themeReset(d), `Đã khôi phục giao diện mặc định cho ${NAME[d]}`);
  }

  const base64 = (file: File) =>
    new Promise<string>((ok, fail) => {
      const reader = new FileReader();
      reader.onload = () => ok(String(reader.result).split(',')[1] ?? '');
      reader.onerror = () => fail(new Error('Không đọc được ảnh này'));
      reader.readAsDataURL(file);
    });

  async function addImage(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    err = '';
    if (!['image/png', 'image/jpeg', 'image/webp'].includes(file.type)) {
      err = 'Chỉ nhận ảnh PNG, JPG hoặc WebP';
      return;
    }
    if (file.size > MAX_BYTES) {
      err = 'Ảnh lớn hơn 5 MB, hãy chọn ảnh nhỏ hơn';
      return;
    }
    try {
      const added = await api.themeImageAdd(file.name, await base64(file));
      if (sent.length < MAX_SENT && !sent.includes(added.id)) sent = [...sent, added.id];
      await refresh();
    } catch (e2) {
      err = errorMessage(e2);
    }
  }

  function removeImage(image: ThemeImage) {
    askConfirm({
      title: 'Xóa ảnh này?',
      body: `Giao diện đang dùng "${image.name}" sẽ không còn hiện ảnh đó.`,
      onConfirm: async () => {
        await api.themeImageDelete(image.id);
        delete pictures[image.id];
        await refresh();
      }
    });
  }

  function toggleSent(id: string) {
    if (sent.includes(id)) sent = sent.filter((x) => x !== id);
    else if (sent.length < MAX_SENT) sent = [...sent, id];
    else showToast(`Chọn tối đa ${MAX_SENT} ảnh`);
  }

  async function importFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file || !device) return;
    const mine = ++turn;
    err = '';
    try {
      const look = await api.themeImport(device, await file.text());
      if (mine !== turn) return;
      draft = look;
      await refresh();
    } catch (e2) {
      err = errorMessage(e2);
    }
  }

  async function exportFile() {
    if (!device) return;
    const dest = await api.pickSaveFile(`giao-dien-${device}.json`, [{ name: 'Giao diện Self Manager', extensions: ['json'] }]);
    if (!dest) return;
    try {
      await api.themeExport(device, dest);
      showToast('Đã lưu file giao diện');
    } catch (e) {
      err = errorMessage(e);
    }
  }
</script>

<section class="the rong" data-id="cd-giao-dien" data-feature="cai-dat giao-dien">
  <div class="the-tieu-de">
    <h2>Tạo giao diện của riêng bạn</h2>
    <button class="khoi-phuc" data-id="cd-giao-dien-khoi-phuc" title="Phím tắt: Ctrl+Alt+0" disabled={saving} onclick={reset}>↺ Khôi phục mặc định</button>
  </div>
  <p class="nho">Đổi màu, font, nền, biểu tượng và trang trí. Bố cục và dữ liệu giữ nguyên. Trên máy tính, bấm Ctrl+Alt+0 để về mặc định bất cứ lúc nào.</p>

  <div class="hang" style="margin-top:12px">
    {#each ['laptop', 'phone'] as const as d (d)}
      <button class={device === d ? 'nut' : 'nut-phu'} aria-pressed={device === d} data-id="cd-giao-dien-{d}" disabled={designing || saving} onclick={() => open(d)}>
        {d === 'laptop' ? '💻' : '📱'} Thiết kế cho {NAME[d]}
      </button>
    {/each}
  </div>

  {#if device}
    <div class="xuong">
      <div class="nhom-o">
        <label class="nhan-o" for="cd-gd-mo-ta">{draft ? 'Muốn sửa gì thêm?' : 'Bạn muốn giao diện trông thế nào?'}</label>
        <textarea id="cd-gd-mo-ta" class="o-dien" maxlength="1000" data-id="cd-gd-mo-ta" bind:value={wish} placeholder="Ví dụ: tông hồng pastel, dễ thương, nhiều nơ và trái tim"></textarea>
      </div>

      <div class="hang" data-id="cd-gd-anh">
        {#each images as image (image.id)}
          <div class="anh" class:chon={sent.includes(image.id)}>
            <button class="anh-chon" aria-pressed={sent.includes(image.id)} title="Dùng ảnh này khi nhờ AI thiết kế" onclick={() => toggleSent(image.id)}>
              {#if pictures[image.id]}<img src={pictures[image.id]} alt={image.name} />{:else}{image.name}{/if}
            </button>
            <button class="anh-xoa" aria-label="Xóa ảnh {image.name}" onclick={() => removeImage(image)}>✕</button>
          </div>
        {/each}
        <label class="nut-phu">＋ Thêm ảnh
          <input class="an-nhin" type="file" accept="image/png,image/jpeg,image/webp" data-id="cd-gd-them-anh" onchange={addImage} />
        </label>
      </div>
      <p class="nho">PNG, JPG hoặc WebP, tối đa 5 MB. Ảnh lưu trong app, đã bỏ thông tin vị trí và máy chụp. Ảnh được chọn (viền đậm) sẽ gửi cho AI khi bạn bấm thiết kế.</p>

      {#if route}
        <div class="hang">
          {#if route === 'key'}
            <input class="o-dien pin" type="password" inputmode="numeric" maxlength="6" autocomplete="off" placeholder="Mã PIN AI" aria-label="Mã PIN AI" data-id="cd-gd-pin" bind:value={pin} />
          {/if}
          <button class="nut" data-id="cd-gd-thiet-ke" disabled={designing || saving} onclick={design}>
            {designing ? 'AI đang thiết kế…' : draft ? '✨ Làm lại' : '✨ Nhờ AI thiết kế'}
          </button>
          <span class="nho" data-id="cd-gd-ai">{route === 'agent' ? `Dùng ${ai?.agent_name} trên máy này` : 'Dùng khóa API đã lưu'}</span>
        </div>
      {:else if ai}
        <p class="nho" data-id="cd-gd-ai">Chưa có AI nào để thiết kế giúp. Chọn AI trên máy hoặc thêm khóa API ở phần AI của trang này, hoặc dùng giao diện mẫu và chỉnh tay bên dưới.</p>
      {/if}
      {#if err}<p class="loi-gd" role="alert" data-id="cd-gd-loi">{err}</p>{/if}

      <div>
        <h3>Giao diện mẫu</h3>
        <div class="hang" style="margin-top:8px">
          {#each presets as p (p.theme.meta.name)}
            <button class="mau" data-id="cd-gd-mau" disabled={designing} onclick={() => { turn++; err = ''; draft = p; }}>
              <span class="dai-mau" aria-hidden="true">
                {#each [p.theme.colors.background, p.theme.colors.surface, p.theme.colors.primary, p.theme.colors.accent] as c, i (i)}<i style="background:{c}"></i>{/each}
              </span>
              {p.theme.meta.name}
            </button>
          {/each}
        </div>
      </div>

      {#if draft}
        <div class="xem">
          <h3>Xem trước: {draft.theme.meta.name}</h3>
          <ThemePreview look={draft} {device} />
          <div class="hang">
            <button class="nut" data-id="cd-gd-ap-dung" disabled={designing || saving} onclick={apply}>Áp dụng</button>
            <button class="nut-phu" data-id="cd-gd-huy" onclick={cancel}>Hủy</button>
            <label class="hang ca-hai"><input type="checkbox" class="o-tick" data-id="cd-gd-ca-hai" bind:checked={both} /> Dùng cho cả laptop và điện thoại</label>
          </div>
        </div>
      {/if}

      <details>
        <summary data-id="cd-gd-mo-chinh-tay">Chỉnh tay</summary>
        <fieldset disabled={designing}><ThemePickers theme={editing} {images} onChange={change} /></fieldset>
      </details>

      <details>
        <summary data-id="cd-gd-mo-phien-ban">Phiên bản cũ và file ({saved.versions.length})</summary>
        {#each saved.versions as v (v.id)}
          <div class="dong-cai-dat">
            <div class="gian"><b>{v.name}</b><p class="nho">{formatDdMmYyyy(toLocalInputDate(v.created_at))} lúc {toLocalInputTime(v.created_at)}</p></div>
            <button class="nut-nho" data-id="cd-gd-dung-lai" disabled={saving} onclick={() => run(() => api.themeRestore(v.id), `Đã quay lại "${v.name}"`)}>Dùng lại</button>
          </div>
        {:else}
          <p class="nho" style="padding:10px 0">Mỗi lần áp dụng sẽ được giữ lại ở đây, tối đa 10 bản gần nhất.</p>
        {/each}
        <div class="hang" style="margin-top:8px">
          <button class="nut-phu" data-id="cd-gd-xuat" disabled={!saved.look} onclick={exportFile}>Xuất ra file</button>
          <label class="nut-phu">Nhập từ file
            <input class="an-nhin" type="file" accept=".json,application/json" data-id="cd-gd-nhap" onchange={importFile} />
          </label>
        </div>
      </details>
    </div>
  {/if}
</section>

<style>
  /* Fixed colours on purpose: this button must read under any theme. */
  .khoi-phuc {
    background: #ffffff;
    color: #1c2b2d;
    border: 1.5px solid #1c2b2d;
    border-radius: 10px;
    padding: 6px 12px;
    min-height: 36px;
    font: 700 13px 'Be Vietnam Pro', 'Segoe UI', sans-serif;
    cursor: pointer;
  }
  .xuong {
    display: flex;
    flex-direction: column;
    gap: 14px;
    margin-top: 16px;
  }
  .xem {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .pin {
    width: 130px;
  }
  .ca-hai {
    cursor: pointer;
    gap: 8px;
  }
  .loi-gd {
    color: var(--nguy-hiem);
    font-weight: 600;
  }
  .an-nhin {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
    overflow: hidden;
  }
  label.nut-phu {
    position: relative;
  }
  label.nut-phu:focus-within {
    outline: 3px solid var(--chinh);
    outline-offset: 2px;
  }
  .anh {
    position: relative;
    border: 2px solid var(--vien);
    border-radius: calc(12px * var(--ti-bo));
    overflow: hidden;
  }
  .anh.chon {
    border-color: var(--chinh);
    box-shadow: 0 0 0 2px var(--chinh);
  }
  .anh-chon {
    width: 72px;
    height: 72px;
    padding: 0;
    border: 0;
    background: var(--be-mat-2);
    cursor: pointer;
    font-size: 11px;
    overflow: hidden;
  }
  .anh-chon img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .anh-xoa {
    position: absolute;
    top: 0;
    right: 0;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    background: rgba(0, 0, 0, 0.65);
    color: #fff;
    cursor: pointer;
    font-size: 12px;
  }
  .mau {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    min-height: 44px;
    border: max(1px, var(--day-vien)) var(--kieu-vien) var(--vien-dam);
    border-radius: calc(11px * var(--ti-bo));
    background: var(--be-mat);
    font-weight: 600;
    cursor: pointer;
  }
  .dai-mau {
    display: flex;
    border: 1px solid var(--vien-dam);
    border-radius: 6px;
    overflow: hidden;
  }
  .dai-mau i {
    width: 14px;
    height: 20px;
  }
  summary {
    cursor: pointer;
    font-weight: 700;
    padding: 6px 0;
  }
  fieldset {
    border: 0;
    margin: 0;
    padding: 0;
    min-width: 0;
  }
</style>
