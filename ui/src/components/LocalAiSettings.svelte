<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '../lib/api';
  import { showToast } from '../lib/uiState.svelte';
  import type { AiAgents, AiStatus } from '../lib/types';

  // Laptop only: AI programs the owner already installed (Claude Code, Gemini CLI, ...).
  let status = $state<AiStatus | null>(null);
  let scan = $state<AiAgents | null>(null);
  let scanning = $state(false);
  let choosing = $state('');

  let installed = $derived(scan?.agents.filter((a) => a.installed) ?? []);
  let supportedNames = $derived(scan?.agents.map((a) => a.name).join(', ') ?? '');
  let otherNames = $derived(scan?.agents.filter((a) => !a.installed).map((a) => a.name).join(', ') ?? '');

  onMount(async () => {
    try {
      status = await api.aiStatus();
    } catch (e) {
      showToast(errorMessage(e));
    }
  });

  async function runScan() {
    scanning = true;
    try {
      scan = await api.aiAgents();
    } catch (e) {
      showToast(errorMessage(e));
    } finally {
      scanning = false;
    }
  }

  async function choose(id: string | null) {
    choosing = id ?? 'none';
    try {
      status = await api.aiChooseAgent(id);
      if (scan) scan = { ...scan, chosen: status.agent };
      showToast(id ? `Sẽ dùng ${status.agent_name} để đọc ảnh` : 'Đã thôi dùng AI trên máy');
    } catch (e) {
      showToast(errorMessage(e));
    } finally {
      choosing = '';
    }
  }
</script>

{#if status?.agents_here}
  <section class="the rong" data-id="cd-ai-tren-may" data-feature="cai-dat thoi-khoa-bieu">
    <div class="the-tieu-de">
      <h2>AI có sẵn trên máy</h2>
      <span class="nho">Dùng AI bạn đã cài (như Claude Code) để đọc ảnh, không cần khóa API</span>
    </div>

    <div class="dong-cai-dat">
      <div class="gian">
        {#if status.agent}
          <b data-id="cd-ai-dang-dung">Đang dùng: {status.agent_name}</b>
          <p class="nho">Ảnh được gửi cho chương trình này. Nó chạy trong thư mục trống, không có công cụ nào, mọi yêu cầu quyền đều bị từ chối.</p>
        {:else}
          <b>Chưa chọn AI trên máy</b>
          <p class="nho">App chỉ tìm chương trình đã cài sẵn, không tự tải hay cài thêm gì.</p>
        {/if}
      </div>
      <button class="nut" data-id="cd-ai-quet" disabled={scanning} onclick={runScan}>
        {scanning ? 'Đang quét...' : 'Quét AI trên máy'}
      </button>
    </div>

    {#if scan}
      {#if installed.length === 0}
        <p class="nho" data-id="cd-ai-khong-thay">Không tìm thấy AI nào trên máy. Hỗ trợ: {supportedNames}.</p>
      {:else}
        <ul class="danh-sach-ai" data-id="cd-ai-danh-sach">
          {#each installed as agent (agent.id)}
            <li class="dong-cai-dat" data-id={`cd-ai-${agent.id}`}>
              <div class="gian">
                <b>Tìm thấy: {agent.name}</b>
                {#if !agent.usable}
                  <p class="nho" style="color:var(--nguy-hiem)">{agent.note ?? 'Không đọc được ảnh'}</p>
                {/if}
              </div>
              {#if scan.chosen === agent.id}
                <span class="nho" style="font-weight:700">✓ Đang dùng</span>
              {:else}
                <button
                  class="nut-phu"
                  data-id={`cd-ai-chon-${agent.id}`}
                  disabled={!agent.usable || !!choosing}
                  onclick={() => choose(agent.id)}
                >{choosing === agent.id ? 'Đang kiểm tra...' : 'Dùng để đọc ảnh'}</button>
              {/if}
            </li>
          {/each}
        </ul>
        {#if otherNames}
          <p class="nho">Cũng hỗ trợ (chưa cài trên máy): {otherNames}.</p>
        {/if}
      {/if}
    {/if}

    {#if status.agent}
      <div class="hang" style="margin-top:10px">
        <button class="nut-phu" data-id="cd-ai-bo-chon" disabled={!!choosing} onclick={() => choose(null)}>Thôi dùng, quay lại khóa API</button>
      </div>
    {/if}
  </section>
{/if}

<style>
  .danh-sach-ai {
    list-style: none;
    margin: 0;
    padding: 0;
  }
</style>
