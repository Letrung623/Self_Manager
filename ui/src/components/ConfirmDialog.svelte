<script lang="ts">
  import { confirmState, closeConfirm } from '../lib/uiState.svelte';

  let busy = $state(false);

  async function handleConfirm() {
    if (!confirmState.onConfirm || busy) return;
    busy = true;
    try {
      await confirmState.onConfirm();
      closeConfirm();
    } finally {
      busy = false;
    }
  }
</script>

{#if confirmState.open}
  <div class="o-bat-len" data-id="o-xac-nhan">
    <div class="o-bat-len-than">
      <div class="o-bat-len-dau">
        <h2>{confirmState.title}</h2>
        <button class="nut-icon" onclick={closeConfirm} aria-label="Đóng">✕</button>
      </div>
      <div class="o-bat-len-noi">
        <p class="mo-ta">{confirmState.body}</p>
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" onclick={closeConfirm}>Hủy</button>
        <button
          class={confirmState.danger ? 'nut nut-nguy' : 'nut'}
          style={confirmState.danger ? 'background:var(--nguy-hiem);border-color:var(--nguy-hiem);color:var(--trong);box-shadow:none' : ''}
          disabled={busy}
          onclick={handleConfirm}
        >
          {confirmState.confirmLabel}
        </button>
      </div>
    </div>
  </div>
{/if}
