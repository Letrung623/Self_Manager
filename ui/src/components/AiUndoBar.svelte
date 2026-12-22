<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '../lib/api';
  import { formatDueShort } from '../lib/format';
  import { askConfirm, showToast } from '../lib/uiState.svelte';
  import type { AiUndo } from '../lib/types';

  // Timetable changes made by an outside AI app (MCP), each with an undo button.
  // The list lives only on this computer and each entry expires after 5 days.

  let undos = $state<AiUndo[]>([]);

  const ACTIONS: Record<string, string> = {
    create_timetable: 'tạo',
    rename_timetable: 'đổi tên',
    activate_timetable: 'kích hoạt',
    delete_timetable: 'xóa',
    save_event: 'sửa sự kiện trong',
    delete_event: 'xóa sự kiện trong',
    save_category: 'sửa đầu việc',
    delete_category: 'xóa đầu việc'
  };

  function describe(u: AiUndo): string {
    const verb = ACTIONS[u.action] ?? 'sửa';
    const target = u.timetable_name ? ` “${u.timetable_name}”` : '';
    return `${u.client} đã ${verb}${target} lúc ${formatDueShort(u.created_at)}`;
  }

  function daysLeft(u: AiUndo): number {
    return Math.max(1, Math.ceil((u.expires_at - Date.now()) / 86_400_000));
  }

  async function load() {
    try {
      undos = (await api.aiUndoList()).undos;
    } catch {
      undos = [];
    }
  }

  function restore(u: AiUndo) {
    askConfirm({
      title: 'Hoàn lại thay đổi của AI',
      body: `Đưa thời khóa biểu về lúc trước khi ${describe(u)}? Những thay đổi sau lúc đó trong cùng thời khóa biểu cũng mất.`,
      confirmLabel: 'Hoàn lại',
      danger: false,
      onConfirm: async () => {
        try {
          const res = await api.aiUndoRestore(u.id);
          const notes: string[] = [];
          if (res.skipped_events > 0) notes.push(`${res.skipped_events} sự kiện chưa đủ thông tin không khôi phục được`);
          if (res.kept_categories > 0) notes.push(`giữ lại ${res.kept_categories} đầu việc đang được dùng`);
          showToast(notes.length ? `Đã hoàn lại, ${notes.join(', ')}` : 'Đã hoàn lại thời khóa biểu');
        } catch (e) {
          showToast(errorMessage(e));
        }
        await load();
      }
    });
  }

  onMount(() => {
    load();
    let unlisten: (() => void) | null = null;
    api.onEvent('data_changed', () => load()).then((u) => (unlisten = u));
    return () => unlisten?.();
  });
</script>

{#if undos.length > 0}
  <div class="danh-sach-ai" data-id="khu-hoan-lai-ai" data-feature="thoi-khoa-bieu">
    {#each undos as u (u.id)}
      <div class="dai dai-ai" data-id="dai-ai-{u.id}">
        <span class="bieu" aria-hidden="true">🤖</span>
        <span class="gian">{describe(u)} <span class="chip">còn {daysLeft(u)} ngày</span></span>
        <button class="nut-phu" data-id="nut-hoan-lai-{u.id}" onclick={() => restore(u)}>↩ Hoàn lại</button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .danh-sach-ai {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-bottom: 14px;
  }
</style>
