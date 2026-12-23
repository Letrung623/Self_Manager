<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    id,
    title,
    onClose,
    children
  }: { id: string; title: string; onClose: () => void; children: Snippet } = $props();

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') onClose();
  }
</script>

<svelte:window onkeydown={onKey} />

<div
  class="man"
  role="presentation"
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
>
  <div class="sheet" role="dialog" aria-modal="true" aria-labelledby="{id}-tieu-de" data-id={id}>
    <h2 id="{id}-tieu-de">{title}</h2>
    {@render children()}
  </div>
</div>

<style>
  .man {
    position: fixed;
    inset: 0;
    background: var(--mo);
    z-index: 50;
    display: flex;
    align-items: flex-end;
    animation: hien 0.18s;
  }
  .sheet {
    width: 100%;
    background: var(--nen);
    border-radius: calc(24px * var(--ti-bo)) calc(24px * var(--ti-bo)) 0 0;
    padding: 10px 16px max(20px, env(safe-area-inset-bottom));
    display: flex;
    flex-direction: column;
    gap: 12px;
    max-height: 86%;
    overflow-y: auto;
    overscroll-behavior: contain;
    animation: len 0.22s ease-out;
  }
  .sheet::before {
    content: '';
    align-self: center;
    width: 44px;
    height: 5px;
    border-radius: 99px;
    background: var(--vien2);
  }
  h2 {
    font-size: calc(19px * var(--ti-chu));
    font-weight: 800;
  }
  @keyframes hien {
    from {
      opacity: 0;
    }
  }
  @keyframes len {
    from {
      translate: 0 100%;
    }
  }
</style>
