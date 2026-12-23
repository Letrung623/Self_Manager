<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '../lib/api';
  import { showToast } from '../lib/uiState.svelte';

  let {
    hold,
    beforeInstall
  }: {
    /** Not now: installing would close the app in the middle of something. */
    hold: boolean;
    beforeInstall: () => Promise<void>;
  } = $props();

  const HIDE_AFTER_MS = 15_000;

  let ready = $state<string | null>(null);
  /** The version already shown in this run of the app; it comes back at the next start. */
  let done = $state<string | null>(null);
  let resting = $state(false);
  let busy = $state(false);
  const visible = $derived(ready !== null && ready !== done && !hold);

  onMount(() => {
    async function load() {
      try {
        const s = await api.updateStatus();
        ready = s.available && s.enabled ? s.ready_version : null;
      } catch {
        ready = null;
      }
    }
    load();
    let unlisten: (() => void) | null = null;
    api.onEvent('update_ready', load).then((u) => (unlisten = u));
    return () => unlisten?.();
  });

  $effect(() => {
    if (!visible || resting || busy) return;
    const t = setTimeout(() => (done = ready), HIDE_AFTER_MS);
    return () => clearTimeout(t);
  });

  async function install() {
    busy = true;
    try {
      await beforeInstall();
      await api.updateInstall();
    } catch (e) {
      showToast(errorMessage(e), 5000);
    } finally {
      busy = false;
    }
  }
</script>

{#if visible}
  <div
    class="bao-ban-moi"
    role="status"
    data-id="bao-ban-moi"
    onpointerenter={() => (resting = true)}
    onpointerleave={() => (resting = false)}
    onfocusin={() => (resting = true)}
    onfocusout={() => (resting = false)}
  >
    <span class="chu">Đã có bản <b>{ready}</b></span>
    <button class="nut" data-id="nut-cap-nhat" disabled={busy} onclick={install}>
      {busy ? 'Đang mở bộ cài…' : 'Cập nhật'}
    </button>
    <button class="nut-phu" data-id="nut-de-sau" disabled={busy} onclick={() => (done = ready)}>Để sau</button>
  </div>
{/if}

<style>
  .bao-ban-moi {
    position: fixed; right: 20px; bottom: 20px; z-index: 40; max-width: calc(100vw - 40px);
    display: flex; flex-wrap: wrap; align-items: center; gap: 10px; padding: 12px 14px;
    background: var(--be-mat); color: var(--chu); box-shadow: var(--bong-lon);
    border: var(--day-vien) var(--kieu-vien) var(--vien-dam); border-radius: calc(13px * var(--ti-bo));
    animation: hien .22s ease-out;
  }
  .chu { margin-right: 6px; }
  @keyframes hien { from { opacity: 0; transform: translateY(8px); } }
  @media (prefers-reduced-motion: reduce) { .bao-ban-moi { animation-name: mo; } }
  @keyframes mo { from { opacity: 0; } }
</style>
