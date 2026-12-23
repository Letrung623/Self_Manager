<script lang="ts">
  import { areaIcon, themeState } from '../lib/theme.svelte';
  import type { Look, ThemeArea } from '../lib/types';

  /** `glyph` is the app's own icon, used unless the theme brings a set. */
  let { area, glyph, look }: { area: ThemeArea; glyph: string; look?: Look } = $props();

  let icon = $derived(areaIcon(look ?? themeState.look, area));
</script>

{#if icon}<svg viewBox="0 0 24 24" aria-hidden="true">{@html icon}</svg>{:else}{glyph}{/if}

<style>
  svg {
    width: 1.2em;
    height: 1.2em;
    vertical-align: -0.2em;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
