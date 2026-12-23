<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage, type AiAppId, type McpActivity, type McpAppLink, type McpStatus } from '../lib/api';
  import { aiToolLabel } from '../lib/aiTools';
  import { askConfirm, showToast } from '../lib/uiState.svelte';

  let status = $state<McpStatus | null>(null);
  let busy = $state(false);

  async function load() {
    try {
      status = await api.mcpStatus();
    } catch {
      status = null;
    }
  }

  onMount(() => {
    load();
    let unlisten: (() => void) | null = null;
    api
      .onEvent('ai_activity', (p) => {
        if (!status) return;
        status.activity = [p as McpActivity, ...(status.activity ?? [])].slice(0, 50);
      })
      .then((u) => (unlisten = u));
    let unlistenLinked: (() => void) | null = null;
    api.onEvent('ai_app_linked', () => load()).then((u) => (unlistenLinked = u));
    return () => {
      unlisten?.();
      unlistenLinked?.();
    };
  });

  async function toggle(e: Event) {
    const box = e.currentTarget as HTMLInputElement;
    busy = true;
    try {
      status = await api.mcpSetEnabled(box.checked);
      showToast(status.enabled ? 'Đã bật kết nối với app AI' : 'Đã tắt kết nối với app AI; app AI không còn dùng được Self Manager');
    } catch (err) {
      showToast(errorMessage(err));
    } finally {
      busy = false;
      box.checked = status?.enabled ?? false;
    }
  }

  function newKey() {
    askConfirm({
      title: 'Tạo khóa mới?',
      body: 'Mọi app AI đang kết nối sẽ bị ngắt ngay. Các app đã bấm Kết nối sẽ tự dùng khóa mới ở lần gọi sau. Dùng khi bạn nghi có chương trình lạ đọc được khóa cũ.',
      confirmLabel: 'Tạo khóa mới',
      danger: false,
      onConfirm: async () => {
        status = await api.mcpNewKey();
        showToast('Đã tạo khóa mới');
      }
    });
  }

  function change(link: McpAppLink) {
    const connect = !link.connected;
    const body = connect
      ? `App sẽ thêm mục “self-manager” vào ${link.config_file} để ${link.label} mở được Self Manager. File cũ được sao lưu bên cạnh (đuôi .self-manager-backup); các mục khác giữ nguyên.`
      : `App sẽ bỏ mục “self-manager” khỏi ${link.config_file} và không tự kết nối lại nữa, cho tới khi bạn bấm Kết nối. File cũ được sao lưu bên cạnh; các mục khác giữ nguyên.`;
    askConfirm({
      title: connect ? `Kết nối với ${link.label}?` : `Ngắt kết nối ${link.label}?`,
      body,
      confirmLabel: connect ? 'Kết nối' : 'Ngắt kết nối',
      danger: !connect,
      onConfirm: () => run(link.app, link.label, connect)
    });
  }

  async function run(app: AiAppId, label: string, connect: boolean) {
    try {
      const res = await api.mcpConnect(app, connect);
      status = res.status;
      const restart = res.changed.restart ? ` Hãy tắt hẳn rồi mở lại ${label}.` : '';
      showToast(connect ? `Đã kết nối với ${label}.${restart}` : `Đã ngắt kết nối ${label}.${restart}`, 4500);
    } catch (err) {
      showToast(errorMessage(err), 4500);
    }
  }

  function time(ms: number) {
    const d = new Date(ms);
    const p = (n: number) => String(n).padStart(2, '0');
    return `${p(d.getHours())}:${p(d.getMinutes())} ${p(d.getDate())}/${p(d.getMonth() + 1)}`;
  }
</script>

{#if status?.available}
  <section class="the rong" data-id="cd-mcp" data-feature="cai-dat">
    <div class="the-tieu-de">
      <h2>Kết nối với app AI</h2>
      <span class="nho">Chỉ app AI chạy trên máy này · không chạm được Nhật ký, khóa API và đồng bộ</span>
    </div>
    <div class="dong-cai-dat">
      <div class="gian">
        <b>Cho app AI dùng Self Manager</b>
        <p class="nho">
          Claude, Cursor… đọc và sửa việc, Pomodoro, thời khóa biểu, lộ trình, mục tiêu và cài đặt chung. Mỗi lần AI
          sửa đều hiện thông báo; thời khóa biểu AI sửa có nút Hoàn lại.
        </p>
      </div>
      <input
        type="checkbox"
        class="cong-tac"
        data-id="cd-cong-tac-mcp"
        aria-label="Cho app AI dùng Self Manager"
        checked={status.enabled}
        disabled={busy}
        onchange={toggle}
      />
    </div>
    <div class="dong-cai-dat">
      <div class="gian">
        <b>Khóa kết nối</b>
        <p class="nho">Đổi mỗi lần mở app. Tạo khóa mới để ngắt ngay mọi app AI đang kết nối.</p>
      </div>
      <button class="nut-phu" data-id="cd-mcp-khoa-moi" disabled={!status.running} onclick={newKey}>Tạo khóa mới</button>
    </div>

    <div data-id="cd-mcp-app">
      <p class="nho" data-id="cd-mcp-tu-ket-noi">
        App tự tìm các app AI trên máy và tự kết nối, bạn không cần làm gì. App nào bạn bấm Ngắt kết nối thì sẽ không tự nối lại.
      </p>
      {#each status.apps ?? [] as link (link.app)}
        <div class="dong-cai-dat" data-id="cd-mcp-app-{link.app}">
          <div class="gian">
            <b>{link.label}</b>
            <span class={link.connected ? 'chip chip-xanh' : 'chip'}>
              {link.connected ? 'Đã kết nối' : link.installed ? 'Chưa kết nối' : 'Chưa thấy trên máy'}
            </span>
          </div>
          <button
            class={link.connected ? 'nut-phu' : 'nut'}
            data-id="cd-mcp-ket-noi-{link.app}"
            disabled={!link.connected && !link.installed}
            onclick={() => change(link)}
          >{link.connected ? 'Ngắt kết nối' : 'Kết nối'}</button>
        </div>
      {/each}
      <p class="nho">ChatGPT chưa hỗ trợ: nó cần máy chủ trên mạng, còn Self Manager chỉ mở cho app trên máy này.</p>
    </div>

    <div data-id="cd-mcp-hoat-dong">
      <b>Hoạt động gần đây</b>
      {#if (status.activity ?? []).length === 0}
        <p class="nho">Chưa có thay đổi nào từ app AI kể từ khi mở app.</p>
      {:else}
        <ul class="ds-hoat-dong">
          {#each status.activity ?? [] as a, i (a.at + ':' + i)}
            <li class:that-bai={!a.ok}>
              <span class="nho">{time(a.at)}</span>
              {a.client} {aiToolLabel(a.tool)}{a.ok ? '' : ' (không thành công)'}
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </section>
{/if}

<style>
  .ds-hoat-dong { list-style: none; margin: 6px 0 0; padding: 0; max-height: 220px; overflow-y: auto; display: grid; gap: 4px; }
  .ds-hoat-dong li { font-size: calc(13px * var(--ti-chu)); }
  .ds-hoat-dong .nho { margin-right: 6px; }
  .that-bai { color: var(--nguy-hiem); }
</style>
