<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage, type UpdateStatus } from '../lib/api';
  import { showToast } from '../lib/uiState.svelte';

  let status = $state<UpdateStatus | null>(null);
  let busy = $state(false);
  let refused = $state(false);

  async function load() {
    try {
      status = await api.updateStatus();
    } catch {
      status = null;
    }
  }

  onMount(() => {
    load();
    let unlisten: (() => void) | null = null;
    api.onEvent('update_ready', load).then((u) => (unlisten = u));
    return () => unlisten?.();
  });

  async function checkNow() {
    busy = true;
    try {
      status = await api.updateCheck();
      if (!status.ready_version) showToast('Bạn đang dùng bản mới nhất');
    } catch (err) {
      showToast(errorMessage(err));
    } finally {
      busy = false;
    }
  }

  async function install() {
    busy = true;
    try {
      await api.updateInstall();
    } catch (err) {
      showToast(errorMessage(err), 5000);
    } finally {
      busy = false;
    }
  }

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
          {#if status.can_check}
            App tải sẵn bản mới từ trang phát hành của Self Manager rồi báo bạn. Chỉ cài khi bạn bấm Cập nhật.
          {:else}
            Mỗi ngày một lần, khi đang dùng Wi-Fi, app tìm bản mới trên trang phát hành của Self Manager rồi tự cài.
          {/if}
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
    {#if status.can_check}
      <div class="dong-cai-dat">
        <div class="gian">
          <b>{status.ready_version ? `Đã có bản ${status.ready_version}` : 'Kiểm tra bản mới'}</b>
          {#if status.ready_version}
            <p class="nho">App sẽ đóng, cài rồi tự mở lại. Dữ liệu của bạn giữ nguyên.</p>
          {/if}
        </div>
        {#if status.ready_version}
          <button class="nut" data-id="cd-cai-ban-moi" disabled={busy} onclick={install}>Cập nhật</button>
        {:else}
          <button class="nut-phu" data-id="cd-kiem-tra-ban-moi" disabled={busy} onclick={checkNow}>
            {busy ? 'Đang kiểm tra…' : 'Kiểm tra ngay'}
          </button>
        {/if}
      </div>
    {/if}
  </section>
{/if}
