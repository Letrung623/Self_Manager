<script lang="ts">
  import { errorMessage } from '../lib/api';
  import { confirmState, closeConfirm, showToast } from '../lib/uiState.svelte';
  import Dialog from './Dialog.svelte';

  let busy = $state(false);

  async function handleConfirm() {
    if (!confirmState.onConfirm || busy) return;
    busy = true;
    try {
      await confirmState.onConfirm();
    } catch (e) {
      showToast(errorMessage(e));
    } finally {
      busy = false;
      closeConfirm();
    }
  }

  function cancel() {
    if (busy) return;
    const { onCancel } = confirmState;
    closeConfirm();
    void onCancel?.();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && confirmState.open) {
      e.stopImmediatePropagation();
      cancel();
    }
  }
</script>

<svelte:window onkeydowncapture={onKey} />

{#if confirmState.open}
  <Dialog id="o-xac-nhan" title={confirmState.title} onClose={cancel} closeLabel="Đóng" {busy}>
    <p class="mo-ta">{confirmState.body}</p>
    {#snippet footer()}
      <button class="nut-phu" disabled={busy} onclick={cancel}>Hủy</button>
      <button
        class={confirmState.danger ? 'nut nut-nguy' : 'nut'}
        style={confirmState.danger ? 'background:var(--nguy-hiem);border-color:var(--nguy-hiem);color:var(--tren-nguy);box-shadow:none' : ''}
        disabled={busy}
        onclick={handleConfirm}
      >
        {confirmState.confirmLabel}
      </button>
    {/snippet}
  </Dialog>
{/if}
