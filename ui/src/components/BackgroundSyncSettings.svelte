<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage, type BackgroundSyncStatus } from '../lib/api';
  import { showToast } from '../lib/uiState.svelte';

  let status = $state<BackgroundSyncStatus | null>(null);
  let busy = $state(false);

  onMount(async () => {
    try {
      status = await api.backgroundSyncStatus();
    } catch {
      status = null;
    }
  });

  async function toggle(e: Event) {
    const box = e.currentTarget as HTMLInputElement;
    busy = true;
    try {
      status = await api.backgroundSyncSet(box.checked);
    } catch (err) {
      showToast(errorMessage(err));
    } finally {
      busy = false;
      box.checked = status?.enabled ?? false;
    }
  }
</script>

{#if status?.available}
  <section class="the" data-id="cd-dong-bo-nen" data-feature="cai-dat">
    <div class="the-tieu-de"><h2>Đồng bộ nền</h2></div>
    <div class="dong-cai-dat">
      <div class="gian">
        <b>Đồng bộ cả khi tắt màn hình</b>
        <p class="nho">
          Giữ kết nối với máy đã ghép khi tắt màn hình, kèm một thông báo cố định “Self Manager đang đồng bộ”.
          Tốn pin hơn một chút.
        </p>
      </div>
      <input
        type="checkbox"
        class="cong-tac"
        data-id="cd-cong-tac-dong-bo-nen"
        aria-label="Đồng bộ cả khi tắt màn hình"
        checked={status.enabled}
        disabled={busy}
        onchange={toggle}
      />
    </div>
  </section>
{/if}
