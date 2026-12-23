<script lang="ts">
  import { errorMessage } from '../lib/api';
  import { confirmState, closeConfirm, showToast } from '../lib/uiState.svelte';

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

  // Runs before the pages' own Escape handlers, so only the top dialog closes.
  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && confirmState.open) {
      e.stopImmediatePropagation();
      closeConfirm();
    }
  }
</script>

<svelte:window onkeydowncapture={onKey} />

{#if confirmState.open}
  <div class="o-bat-len" data-id="o-xac-nhan">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-xac-nhan-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-xac-nhan-tieu-de">{confirmState.title}</h2>
        <button class="nut-icon" onclick={closeConfirm} aria-label="Đóng">✕</button>
      </div>
      <div class="o-bat-len-noi">
        <p class="mo-ta">{confirmState.body}</p>
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" onclick={closeConfirm}>Hủy</button>
        <button
          class={confirmState.danger ? 'nut nut-nguy' : 'nut'}
          style={confirmState.danger ? 'background:var(--nguy-hiem);border-color:var(--nguy-hiem);color:var(--tren-nguy);box-shadow:none' : ''}
          disabled={busy}
          onclick={handleConfirm}
        >
          {confirmState.confirmLabel}
        </button>
      </div>
    </div>
  </div>
{/if}
