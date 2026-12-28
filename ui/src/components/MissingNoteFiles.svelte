<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '../lib/api';
  import { askConfirm, confirmState, showToast } from '../lib/uiState.svelte';
  import type { NoteFolderStatus } from '../lib/types';

  let { hold = false }: { hold?: boolean } = $props();

  type Missing = NoteFolderStatus['missing'];
  const NAMES_SHOWN = 5;

  let missing = $state.raw<Missing>([]);
  let asked = new Set<string>();

  function follow(status: NoteFolderStatus) {
    const now = new Set(status.missing.map((m) => m.id));
    asked = new Set([...asked].filter((id) => now.has(id)));
    missing = status.missing;
  }

  async function answer(files: Missing, remove: boolean) {
    follow(await api.noteFolderMissing(files.map((m) => m.id), remove));
    showToast(remove ? 'Đã xóa ghi chú' : 'Đã giữ ghi chú và ghi lại file');
  }

  function question(files: Missing): string {
    const names = files.slice(0, NAMES_SHOWN).map((m) => `“${m.title || 'Chưa có tên'}”`).join(', ');
    const more = files.length > NAMES_SHOWN ? ` và ${files.length - NAMES_SHOWN} ghi chú khác` : '';
    return `File của ${names}${more} không còn trong thư mục. Xóa luôn ghi chú trên mọi máy đã ghép? Bấm Hủy để giữ ghi chú và ghi lại file.`;
  }

  $effect(() => {
    if (hold || confirmState.open) return;
    const files = missing.filter((m) => !asked.has(m.id));
    if (!files.length) return;
    for (const m of files) asked.add(m.id);
    askConfirm({
      title: files.length > 1 ? `Xóa ${files.length} ghi chú?` : 'Xóa ghi chú?',
      body: question(files),
      confirmLabel: 'Xóa ghi chú',
      onConfirm: () => answer(files, true),
      onCancel: () => answer(files, false).catch((e) => showToast(errorMessage(e)))
    });
  });

  onMount(() => {
    let gone = false;
    let unlisten: (() => void) | undefined;
    api.onEvent('note_folder_changed', (p) => follow(p as NoteFolderStatus)).then((u) => (gone ? u() : (unlisten = u)));
    api.noteFolder().then(follow).catch(() => {});
    return () => {
      gone = true;
      unlisten?.();
    };
  });
</script>
