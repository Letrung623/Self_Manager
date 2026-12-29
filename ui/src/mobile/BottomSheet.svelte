<script lang="ts">
  import { onMount, tick, type Snippet } from 'svelte';
  import { closeOrAsk, dismissOutside } from '../lib/dismiss';

  let {
    id,
    title,
    onClose,
    dirty,
    children
  }: {
    id: string;
    title: string;
    onClose: () => void;
    dirty?: () => boolean;
    children: Snippet;
  } = $props();

  const CLOSE_AFTER_PX = 90;
  const FLICK_PX_PER_MS = 0.5;

  let sheet: HTMLElement;
  let pulled = $state(0);
  let pulling = $state(false);
  let leaving = false;

  const requestClose = () => closeOrAsk(dirty?.() ?? false, onClose);

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') requestClose();
  }

  onMount(() => {
    let start: { x: number; y: number; at: number } | null = null;

    const onStart = (e: TouchEvent) => {
      const field = (e.target as Element).closest('textarea');
      const canPull = e.touches.length === 1 && sheet.scrollTop <= 0 && !(field && field.scrollTop > 0);
      start = canPull ? { x: e.touches[0].clientX, y: e.touches[0].clientY, at: e.timeStamp } : null;
    };
    const onMove = (e: TouchEvent) => {
      if (!start) return;
      const dx = e.touches[0].clientX - start.x;
      const dy = e.touches[0].clientY - start.y;
      if (!pulling) {
        if (Math.hypot(dx, dy) < 8) return;
        if (dy <= Math.abs(dx)) {
          start = null;
          return;
        }
        pulling = true;
      }
      if (e.cancelable) e.preventDefault();
      pulled = Math.max(0, dy);
    };
    const onEnd = async (e: TouchEvent) => {
      if (!pulling || !start) return;
      const speed = pulled / Math.max(1, e.timeStamp - start.at);
      const close = e.type === 'touchend' && (pulled > CLOSE_AFTER_PX || (pulled > 30 && speed > FLICK_PX_PER_MS));
      start = null;
      pulling = false;
      if (close) requestClose();
      await tick();
      if (!leaving) pulled = 0;
    };

    sheet.addEventListener('touchstart', onStart, { passive: true });
    sheet.addEventListener('touchmove', onMove, { passive: false });
    sheet.addEventListener('touchend', onEnd);
    sheet.addEventListener('touchcancel', onEnd);
  });

  const still = () => window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;

  function slideAway(node: HTMLElement) {
    leaving = true;
    const from = pulled;
    const rest = Math.max(0, node.offsetHeight - from);
    return {
      duration: still() ? 0 : 180,
      css: (_t: number, u: number) => `translate: 0 ${from + rest * u}px`
    };
  }
  const fadeAway = (_node: HTMLElement) => ({
    duration: still() ? 0 : 180,
    css: (t: number) => `opacity: ${t}`
  });
</script>

<svelte:window onkeydown={onKey} />

<div class="man" role="presentation" use:dismissOutside={requestClose} out:fadeAway|global>
  <div
    bind:this={sheet}
    class="sheet"
    class:dang-keo={pulling}
    style:translate={pulled ? `0 ${pulled}px` : null}
    role="dialog"
    aria-modal="true"
    aria-labelledby="{id}-tieu-de"
    data-id={id}
    out:slideAway|global
  >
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
    animation: hien var(--nhanh) var(--em);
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
    animation: len var(--cham) var(--em);
    transition: translate var(--vua) var(--em);
  }
  .sheet.dang-keo {
    transition: none;
  }
  .sheet::before {
    content: '';
    align-self: center;
    flex: none;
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
