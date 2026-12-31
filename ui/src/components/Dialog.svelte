<script lang="ts">
  import type { Snippet } from 'svelte';
  import { dismissOutside } from '../lib/dismiss';
  import { fadeOut } from '../lib/motion';

  let {
    id,
    title,
    onClose,
    closeId,
    closeLabel,
    busy,
    outsideCloses = false,
    style,
    children,
    footer
  }: {
    id: string;
    title: string;
    onClose: () => void;
    closeId?: string;
    closeLabel?: string;
    busy?: boolean;
    outsideCloses?: boolean;
    style?: string;
    children: Snippet;
    footer?: Snippet;
  } = $props();

  const outside = (node: HTMLElement) => {
    if (outsideCloses) dismissOutside(node, () => onClose());
  };
</script>

<div class="o-bat-len" out:fadeOut data-id={id} role={outsideCloses ? 'presentation' : undefined} use:outside>
  <div class="o-bat-len-than" {style} role="dialog" aria-modal="true" aria-labelledby="{id}-tieu-de">
    <div class="o-bat-len-dau">
      <h2 id="{id}-tieu-de">{title}</h2>
      <button class="nut-icon" data-id={closeId} aria-label={closeLabel} disabled={busy} onclick={onClose}>✕</button>
    </div>
    <div class="o-bat-len-noi">{@render children()}</div>
    {#if footer}<div class="o-bat-len-cuoi">{@render footer()}</div>{/if}
  </div>
</div>
