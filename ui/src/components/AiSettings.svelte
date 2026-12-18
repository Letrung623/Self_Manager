<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '../lib/api';
  import { askConfirm, showToast } from '../lib/uiState.svelte';
  import type { AiProvider, AiStatus } from '../lib/types';

  let status = $state<AiStatus | null>(null);

  // Model and region of the key in use, editable without the PIN.
  let model = $state('');
  let region = $state('');

  // Dialog o-khoa-ai: enter a new key. The key and PINs are cleared as soon as they are sent.
  let keyOpen = $state(false);
  let newProvider = $state<AiProvider>('groq');
  let newRegion = $state('');
  let newModel = $state('');
  let apiKey = $state('');
  let pin1 = $state('');
  let pin2 = $state('');
  let keyErr = $state('');
  let saving = $state(false);

  // Dialog o-thu-ai: check the connection.
  let testOpen = $state(false);
  let testPin = $state('');
  let testErr = $state('');
  let testing = $state(false);

  const info = (id: AiProvider | null) => status?.providers.find((p) => p.id === id) ?? null;
  let current = $derived(info(status?.provider ?? null));
  let chosen = $derived(info(newProvider));

  async function reload() {
    try {
      status = await api.aiStatus();
      model = status.model ?? '';
      region = status.region ?? '';
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  onMount(() => {
    reload();
    let unlisten: (() => void) | null = null;
    api.onEvent('data_changed', () => reload()).then((u) => (unlisten = u));
    return () => unlisten?.();
  });

  function openKeyDialog() {
    newProvider = status?.provider ?? 'groq';
    pickProvider(newProvider);
    apiKey = '';
    pin1 = '';
    pin2 = '';
    keyErr = '';
    keyOpen = true;
  }

  function pickProvider(p: AiProvider) {
    newProvider = p;
    const i = info(p);
    newModel = i?.default_model ?? '';
    newRegion = i?.regions[0]?.id ?? '';
  }

  function closeKeyDialog() {
    apiKey = '';
    pin1 = '';
    pin2 = '';
    keyOpen = false;
  }

  async function saveKey() {
    keyErr = '';
    if (!apiKey.trim()) {
      keyErr = 'Hãy dán khóa API';
      return;
    }
    if (!/^\d{6}$/.test(pin1)) {
      keyErr = 'Mã PIN AI phải gồm 6 chữ số';
      return;
    }
    if (pin1 !== pin2) {
      keyErr = 'Hai lần nhập PIN không khớp';
      return;
    }
    saving = true;
    const key = apiKey.trim();
    const pin = pin1;
    apiKey = '';
    pin1 = '';
    pin2 = '';
    try {
      status = await api.aiSave({
        provider: newProvider,
        ...(newRegion ? { region: newRegion } : {}),
        model: newModel.trim(),
        api_key: key,
        pin
      });
      model = status.model ?? '';
      region = status.region ?? '';
      keyOpen = false;
      showToast('Đã lưu khóa API, đã khóa bằng mã PIN AI');
    } catch (e) {
      keyErr = errorMessage(e);
    } finally {
      saving = false;
    }
  }

  async function saveModel() {
    try {
      status = await api.aiUpdate(model.trim(), region || undefined);
      showToast('Đã lưu model');
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function runTest() {
    testErr = '';
    testing = true;
    const pin = testPin;
    testPin = '';
    try {
      await api.aiTest(pin);
      testOpen = false;
      showToast('Kết nối tốt, AI đã trả lời');
    } catch (e) {
      testErr = errorMessage(e);
    } finally {
      testing = false;
      reload();
    }
  }

  function forget() {
    askConfirm({
      title: 'Xóa khóa API?',
      body: 'Khóa API sẽ bị xóa trên máy này và mọi máy đã ghép. Muốn dùng lại thì nhập khóa mới kèm mã PIN mới.',
      confirmLabel: 'Xóa khóa',
      onConfirm: async () => {
        status = await api.aiForget();
        showToast('Đã xóa khóa API');
      }
    });
  }
</script>

{#if status}
  {#if !status.configured}
    <div class="dong-cai-dat">
      <div class="gian">
        <b>Chưa có khóa API</b>
        <p class="nho">Dán khóa API của Claude, OpenAI, Gemini, DeepSeek, GLM, Qwen hoặc Groq để đọc ảnh chụp thời khóa biểu. Khóa được khóa bằng mã PIN AI riêng.</p>
      </div>
      <button class="nut" data-id="cd-ai-nhap-khoa" onclick={openKeyDialog}>Nhập khóa API</button>
    </div>
  {:else}
    <div class="dong-cai-dat">
      <div class="gian">
        <b>{current?.label ?? status.provider}</b>
        <p class="nho" data-id="cd-ai-goi-y-khoa">Khóa: ••••{status.key_hint}</p>
        {#if !status.usable_here}
          <p class="nho" style="color:var(--nguy-hiem)">Máy này chưa nhận được khóa từ máy đã ghép. Hãy mở app trên máy kia để đồng bộ, hoặc nhập lại khóa.</p>
        {/if}
      </div>
      <button class="nut-phu" data-id="cd-ai-thu" onclick={() => { testPin = ''; testErr = ''; testOpen = true; }}>Kiểm tra kết nối</button>
    </div>
    <div class="dong-cai-dat">
      <div class="gian">
        <label class="nhan-o" for="cd-ai-model"><b>Model</b></label>
        <div class="hang" style="margin-top:6px">
          {#if current && current.regions.length > 0}
            <select class="o-dien" data-id="cd-ai-khu-vuc" aria-label="Khu vực máy chủ" bind:value={region} style="max-width:220px">
              {#each current.regions as r (r.id)}
                <option value={r.id}>{r.label}</option>
              {/each}
            </select>
          {/if}
          <input id="cd-ai-model" class="o-dien" data-id="cd-ai-model" bind:value={model} style="flex:1;min-width:160px" />
          <button class="nut-phu" data-id="cd-ai-luu-model" onclick={saveModel}>Lưu</button>
        </div>
      </div>
    </div>
    <div class="hang" style="margin-top:10px">
      <button class="nut-phu" data-id="cd-ai-doi-khoa" onclick={openKeyDialog}>Đổi khóa API</button>
      <button class="nut-phu" data-id="cd-ai-xoa-khoa" onclick={forget}>Quên PIN / Xóa khóa</button>
    </div>
  {/if}
{/if}

{#if keyOpen && status}
  <div class="o-bat-len" data-id="o-khoa-ai">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-khoa-ai-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-khoa-ai-tieu-de">Nhập khóa API cho AI</h2>
        <button class="nut-icon" aria-label="Đóng" onclick={closeKeyDialog}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <div class="nhom-o">
          <label class="nhan-o" for="ai-nha-cung-cap">Nhà cung cấp</label>
          <select id="ai-nha-cung-cap" class="o-dien" data-id="ai-nha-cung-cap" value={newProvider} onchange={(e) => pickProvider(e.currentTarget.value as AiProvider)}>
            {#each status.providers as p (p.id)}
              <option value={p.id}>{p.label}</option>
            {/each}
          </select>
        </div>
        {#if chosen && chosen.regions.length > 0}
          <div class="nhom-o">
            <label class="nhan-o" for="ai-khu-vuc">Khu vực máy chủ</label>
            <select id="ai-khu-vuc" class="o-dien" data-id="ai-khu-vuc" bind:value={newRegion}>
              {#each chosen.regions as r (r.id)}
                <option value={r.id}>{r.label}</option>
              {/each}
            </select>
          </div>
        {/if}
        <div class="nhom-o">
          <label class="nhan-o" for="ai-model">Model đọc ảnh</label>
          <input id="ai-model" class="o-dien" data-id="ai-model" bind:value={newModel} />
        </div>
        <div class="nhom-o">
          <label class="nhan-o" for="ai-khoa">Khóa API</label>
          <input id="ai-khoa" type="password" autocomplete="off" spellcheck="false" class="o-dien" data-id="ai-khoa" bind:value={apiKey} />
        </div>
        <div class="nhom-o">
          <label class="nhan-o" for="ai-pin">Mã PIN AI (6 số, khác PIN nhật ký cũng được)</label>
          <input id="ai-pin" type="password" inputmode="numeric" maxlength="6" class="o-dien" data-id="ai-pin" bind:value={pin1} />
        </div>
        <div class="nhom-o">
          <label class="nhan-o" for="ai-pin-2">Nhập lại mã PIN AI</label>
          <input id="ai-pin-2" type="password" inputmode="numeric" maxlength="6" class="o-dien" data-id="ai-pin-2" bind:value={pin2} />
        </div>
        <p class="nho">Khóa được mã hóa ngay trên máy, chỉ hiện lại 4 ký tự cuối, và không nằm trong file sao lưu. Quên PIN thì phải xóa khóa và nhập lại.</p>
        {#if keyErr}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{keyErr}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" onclick={closeKeyDialog}>Hủy</button>
        <button class="nut" data-id="ai-luu-khoa" disabled={saving} onclick={saveKey}>{saving ? 'Đang khóa...' : 'Lưu khóa'}</button>
      </div>
    </div>
  </div>
{/if}

{#if testOpen}
  <div class="o-bat-len" data-id="o-thu-ai">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-thu-ai-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-thu-ai-tieu-de">Kiểm tra kết nối AI</h2>
        <button class="nut-icon" aria-label="Đóng" onclick={() => (testOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <p class="mo-ta">Nhập mã PIN AI. App gửi một câu hỏi rất ngắn (không kèm ảnh) để thử khóa và model.</p>
        <input type="password" inputmode="numeric" maxlength="6" class="o-dien" data-id="o-thu-ai-pin" aria-label="Mã PIN AI" bind:value={testPin} />
        {#if testErr}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{testErr}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" onclick={() => (testOpen = false)}>Hủy</button>
        <button class="nut" data-id="o-thu-ai-gui" disabled={testing} onclick={runTest}>{testing ? 'Đang thử...' : 'Thử'}</button>
      </div>
    </div>
  </div>
{/if}
