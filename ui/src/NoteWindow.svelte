<script lang="ts">
  import { onMount } from 'svelte';
  import ConfirmDialog from './components/ConfirmDialog.svelte';
  import NotesPage from './pages/NotesPage.svelte';
  import { api } from './lib/api';
  import { toastMove } from './lib/motion';
  import type { FloatingNote } from './lib/noteWindow';
  import { toastState } from './lib/uiState.svelte';

  let { note }: { note: FloatingNote } = $props();
  let page = $state<NotesPage>();

  onMount(() => {
    let gone = false;
    let unlisten: (() => void) | undefined;
    api
      .onEvent('note_window_close', (p) => {
        if ((p as { id: string }).id === note.id) page?.close();
      })
      .then((u) => (gone ? u() : (unlisten = u)));
    return () => {
      gone = true;
      unlisten?.();
    };
  });
</script>

<NotesPage bind:this={page} floating={note} />

<ConfirmDialog />

{#if toastState.visible}
  <div class="thong-bao-nho" transition:toastMove role="status">{toastState.message}</div>
{/if}
