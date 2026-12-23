<script lang="ts">
  import { pictures } from '../lib/theme.svelte';
  import type { Look } from '../lib/types';

  /** `inside`: fills a preview box instead of the window. */
  let { look, inside = false }: { look: Look; inside?: boolean } = $props();

  let bg = $derived(look.theme.background);
  let effects = $derived(look.theme.effects);
  let picture = $derived(bg.kind === 'image' && bg.image ? pictures[bg.image] : '');
  let base = $derived(
    picture
      ? `linear-gradient(var(--lop-phu), var(--lop-phu)), url("${picture}") center / cover no-repeat`
      : bg.kind === 'gradient'
        ? `linear-gradient(160deg, var(--nen), ${bg.gradient_to})`
        : 'var(--nen)'
  );

  /** Drawn here, never taken from the theme: a theme only names a pattern. */
  const SHAPES: Record<string, string> = {
    dots: '<circle cx="12" cy="12" r="2"/>',
    grid: '<path d="M0 .5h48M.5 0v48" stroke="C" fill="none"/>',
    stars: '<path d="m12 4 2 5 5 .4-4 3.4 1.3 5.2L12 15l-4.300 3 1.300-5.200-4-3.400L10 9zM36 30l1.300 3.300 3.700.3-2.900 2.400.9 3.600-3-2-3 2 .9-3.600-2.900-2.400 3.700-.3z"/>',
    hearts: '<path d="M12 20 5 13a4.500 4.500 0 0 1 7-5.600A4.500 4.500 0 0 1 19 13zM36 42l-4.500-4.500a3 3 0 0 1 4.500-3.700 3 3 0 0 1 4.500 3.700z"/>'
  };
  let color = $derived(look.tokens['--hoa-tiet'] ?? '#888888');
  let pattern = $derived.by(() => {
    if (bg.pattern === 'scanlines') return `repeating-linear-gradient(to bottom, ${color} 0 1px, transparent 1px 4px)`;
    const shape = SHAPES[bg.pattern];
    if (!shape) return '';
    const size = bg.pattern === 'dots' ? 24 : 48;
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${size}" height="${size}" fill="${color}">${shape.replace('"C"', `"${color}"`)}</svg>`;
    return `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;
  });

  /** Fixed spots, so nothing jumps when the page redraws. */
  const SPOTS = [
    [8, 18], [22, 72], [35, 34], [47, 88], [58, 12], [66, 55], [74, 80], [82, 28], [91, 64], [14, 46], [52, 62], [95, 10]
  ];
  let sparkles = $derived(!effects.sparkle || effects.level === 'none' ? [] : SPOTS.slice(0, effects.level === 'lively' ? 12 : 6));
</script>

<div class="nen-giao-dien" class:inside aria-hidden="true" data-id="nen-giao-dien">
  <div class="lop" style="background:{base}"></div>
  {#if pattern}
    <div class="lop hoa-tiet" class:troi={effects.level === 'lively' && bg.pattern !== 'scanlines'} style="background-image:{pattern}"></div>
  {/if}
  {#each sparkles as [x, y], i (i)}
    <span class="lap-lanh" style="left:{x}%;top:{y}%;animation-delay:{(i * 0.7) % 4}s;color:{color}">✦</span>
  {/each}
  <span class="goc-duoi"></span>
</div>

<style>
  .nen-giao-dien {
    position: fixed;
    inset: 0;
    z-index: -1;
    overflow: hidden;
    pointer-events: none;
  }
  .nen-giao-dien.inside {
    position: absolute;
    z-index: 0;
  }
  .lop {
    position: absolute;
    inset: 0;
  }
  .hoa-tiet {
    opacity: 0.13;
  }
  .hoa-tiet.troi {
    inset: -48px;
    animation: troi 14s linear infinite;
  }
  .lap-lanh {
    position: absolute;
    font-size: 14px;
    opacity: 0;
    animation: lap-lanh 4s ease-in-out infinite;
  }
  .goc-duoi {
    position: absolute;
    right: 18px;
    bottom: calc(14px + var(--chan-trang, 0px));
  }
  .inside .goc-duoi {
    right: 8px;
    bottom: 8px;
    zoom: 0.6;
  }
  .goc-duoi::before {
    content: var(--tt-duoi, none);
    display: block;
    width: var(--tt-duoi-co);
    height: var(--tt-duoi-co);
    font-size: calc(var(--tt-duoi-co) * 0.8);
    line-height: 1.2;
    text-align: center;
    background: var(--tt-duoi-anh) center / contain no-repeat;
    opacity: var(--tt-duoi-mo);
  }
  @keyframes lap-lanh {
    0%, 100% { opacity: 0; transform: scale(0.6); }
    50% { opacity: 0.55; transform: scale(1.1); }
  }
  @keyframes troi {
    to { transform: translate(48px, 48px); }
  }
  @media (prefers-reduced-motion: reduce) {
    .hoa-tiet.troi { animation: none; }
    .lap-lanh { animation: none; opacity: 0.35; }
  }
</style>
