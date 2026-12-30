<script lang="ts">
  import { glideTo } from '../lib/motion';
  import type { RowDrag } from '../lib/rowDrag.svelte';

  let { drag }: { drag: Pick<RowDrag<{ id: string }>, 'phase' | 'item' | 'x' | 'y' | 'card' | 'size' | 'grip' | 'landing'> } = $props();

  const showCard = (node: HTMLElement) => {
    if (drag.card) node.append(drag.card);
  };
</script>

{#if drag.phase === 'moving'}
  <div
    class="the-keo"
    data-id="the-keo"
    data-of={drag.item?.id}
    style="left:{drag.x - drag.grip.x}px;top:{drag.y - drag.grip.y}px;width:{drag.size.width}px"
    aria-hidden="true"
    inert
    use:showCard
    out:glideTo={{ to: drag.landing, always: true }}
  ></div>
{/if}

<style>
  .the-keo {
    position: fixed;
    z-index: 50;
    pointer-events: none;
    border-radius: calc(11px * var(--ti-bo));
    background: var(--be-mat);
    box-shadow: 0 0 0 2px var(--chu), var(--bong-lon);
  }
</style>
