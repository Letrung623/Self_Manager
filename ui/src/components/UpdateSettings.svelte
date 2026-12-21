<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage, type UpdateStatus } from '../lib/api';
  import { showToast } from '../lib/uiState.svelte';

  /** Only the phone app updates itself; elsewhere this section stays hidden. */
  let status = $state<UpdateStatus | null>(null);
  let busy = $state(false);
  let refused = $state(false);

  onMount(async () => {
    try {
      status = await api.updateStatus();
    } catch {
      status = null;
    }
  });

  async function toggle(e: Event) {
    const box = e.currentTarget as HTMLInputElement;
    const want = box.checked;
    busy = true;
    try {
      status = await api.updateSet(want);
      refused = want && !status.enabled;
    } catch (err) {
      showToast(errorMessage(err));
    } finally {
      busy = false;
      // The answer may equal the old state (permission refused), which would not redraw.
      box.checked = status?.enabled ?? false;
    }
  }
</script>

{#if status?.available}
  <section class="the" data-id="cd-cap-nhat" data-feature="cai-dat">
    <div class="the-tieu-de"><h2>Cập nhật ứng dụng</h2></div>
    <div class="dong-cai-dat">
      <div class="gian">
        <b>Tự cập nhật phiên bản mới</b>
        <p class="nho">
          Mỗi ngày một lần, khi đang dùng Wi-Fi, app tìm bản mới trên trang phát hành của Self Manager rồi tự cài.
          Đang dùng bản {status.version}.
        </p>
        {#if refused}
          <p class="nho" data-id="cd-cap-nhat-loi">
            Chưa được phép cài ứng dụng nên tự cập nhật vẫn tắt. Bật lại và chọn “Cho phép từ nguồn này”.
          </p>
        {/if}
      </div>
      <input
        type="checkbox"
        class="cong-tac"
        data-id="cd-cong-tac-cap-nhat"
        aria-label="Tự cập nhật phiên bản mới"
        checked={status.enabled}
        disabled={busy}
        onchange={toggle}
      />
    </div>
  </section>
{/if}
