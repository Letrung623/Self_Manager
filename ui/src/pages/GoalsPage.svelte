<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage, onEvents } from '../lib/api';
  import Dialog from '../components/Dialog.svelte';
  import TextField from '../lib/TextField.svelte';
  import { askConfirm, orToast, showToast } from '../lib/uiState.svelte';
  import type { Goal } from '../lib/types';

  let {
    onGoalToRoadmap
  }: {
    onGoalToRoadmap?: (title: string) => void;
  } = $props();

  const LEVELS = {
    year: { cls: 'tang-nam', label: '1 năm', child: 'quarter', addTitle: 'Thêm mục tiêu 3 tháng' },
    quarter: { cls: 'tang-quy', label: '3 tháng', child: 'week', addTitle: 'Thêm mục tiêu tuần' }
  } as const;

  let goals = $state<Goal[]>([]);

  let dialogOpen = $state(false);
  let editId = $state<string | null>(null);
  let fLevel = $state<Goal['level']>('year');
  let fParentId = $state<string | null>(null);
  let fTitle = $state('');
  let fError = $state('');

  export async function reload() {
    await orToast(async () => {
      goals = (await api.goalTree()).goals;
    });
  }

  onMount(() => {
    reload();
    return onEvents({ data_changed: reload });
  });

  function openAdd(level: Goal['level'], parentId: string | null) {
    editId = null;
    fLevel = level;
    fParentId = parentId;
    fTitle = '';
    fError = '';
    dialogOpen = true;
  }

  function openEdit(g: Goal) {
    editId = g.id;
    fLevel = g.level;
    fParentId = g.parent_id;
    fTitle = g.title;
    fError = '';
    dialogOpen = true;
  }

  async function saveGoal() {
    fError = '';
    try {
      await api.goalSave({
        id: editId ?? undefined,
        level: fLevel,
        parent_id: fLevel === 'year' ? null : fParentId,
        title: fTitle
      });
      dialogOpen = false;
      await reload();
    } catch (e) {
      fError = errorMessage(e);
    }
  }

  const toggleAchieved = (g: Goal) =>
    orToast(async () => {
      await api.goalSetAchieved(g.id, !g.achieved);
      await reload();
    });

  function subtreeCount(rootId: string): number {
    const ids = [rootId];
    for (const id of ids) {
      for (const g of goals) if (g.parent_id === id) ids.push(g.id);
    }
    return ids.length;
  }

  function deleteGoalDialog() {
    if (!editId) return;
    const id = editId;
    const cnt = subtreeCount(id);
    const body =
      cnt > 1
        ? `Xóa mục tiêu này sẽ xóa cả ${cnt - 1} mục tiêu con bên dưới (tổng ${cnt} mục). Tiếp tục?`
        : 'Bạn chắc chắn muốn xóa mục tiêu này?';
    askConfirm({
      title: 'Xóa mục tiêu',
      body,
      onConfirm: async () => {
        await api.goalDelete(id, cnt);
        dialogOpen = false;
        showToast('Đã xóa mục tiêu');
        await reload();
      }
    });
  }

  const sendToActuallyOutput = (g: Goal) =>
    orToast(async () => {
      await api.goalToTask(g.id);
      showToast('Đã tạo việc ở Actually Output');
    });

  const yearGoals = $derived(goals.filter((g) => g.level === 'year'));
  const validParents = $derived(goals.filter((g) => g.level === (fLevel === 'week' ? 'quarter' : 'year')));

  function inSummary(run: () => void) {
    return (e: MouseEvent) => {
      e.preventDefault();
      e.stopPropagation();
      run();
    };
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (dialogOpen = false)} />

{#snippet branchRow(g: Goal, level: 'year' | 'quarter')}
  {@const { cls, label, child, addTitle } = LEVELS[level]}
  <summary class="dong-muc-tieu" class:dat={g.achieved}>
    <span class="mui-ten">▶</span>
    <input
      type="checkbox"
      class="o-tick"
      checked={g.achieved}
      onclick={(e) => e.stopPropagation()}
      onchange={() => toggleAchieved(g)}
    />
    <span class="tang {cls}">{label}</span>
    <button type="button" class="ten-viec ten" onclick={inSummary(() => openEdit(g))}><span class="gach-xong">{g.title}</span></button>
    {#if level === 'quarter' && g.progress_percent !== null}
      <span class="tien-do-nho an-dt">
        <i><span style="width:{g.progress_percent}%"></span></i>{g.progress_percent}%
      </span>
    {/if}
    <button class="nut-icon" title={addTitle} onclick={inSummary(() => openAdd(child, g.id))}>＋</button>
  </summary>
{/snippet}

<section data-page data-id="trang-muc-tieu" data-feature="muc-tieu">
  <div class="trang">
    <div class="tieu-de-trang">
      <div>
        <h1>Mục tiêu</h1>
        <p class="mo-ta">Năm → 3 tháng → tuần. Mục tiêu tuần bấm một cái là thành việc cụ thể.</p>
      </div>
      <button
        class="nut"
        data-id="nut-them-muc-tieu-nam"
        onclick={() => openAdd('year', null)}
      >+ Mục tiêu năm</button>
    </div>

    <div class="cay" data-id="cay-muc-tieu" data-feature="muc-tieu">
      {#each yearGoals as yg (yg.id)}
        {@const quarters = goals.filter((g) => g.level === 'quarter' && g.parent_id === yg.id)}
        <details class="muc-nam" open data-id={yg.id}>
          {@render branchRow(yg, 'year')}

          <div class="con">
            {#each quarters as qg (qg.id)}
              {@const weeks = goals.filter((g) => g.level === 'week' && g.parent_id === qg.id)}
              <details open data-id={qg.id}>
                {@render branchRow(qg, 'quarter')}

                <div class="con">
                  {#each weeks as wg (wg.id)}
                    <div class="dong-muc-tieu" class:dat={wg.achieved} data-id={wg.id}>
                      <input
                        type="checkbox"
                        class="o-tick"
                        checked={wg.achieved}
                        onchange={() => toggleAchieved(wg)}
                      />
                      <span class="tang tang-tuan">Tuần</span>
                      <button
                        type="button"
                        class="ten-viec ten"
                        onclick={() => openEdit(wg)}
                      ><span class="gach-xong">{wg.title}</span></button>
                      <span class="nut-tat">
                        <button
                          class="nut-nho"
                          data-id="{wg.id}-sang-ao"
                          onclick={() => sendToActuallyOutput(wg)}
                        >→ Actually Output</button>
                        <button
                          class="nut-nho"
                          data-id="{wg.id}-sang-lt"
                          onclick={() => onGoalToRoadmap?.(wg.title)}
                        >→ Lộ trình</button>
                      </span>
                    </div>
                  {/each}
                </div>
              </details>
            {/each}
          </div>
        </details>
      {/each}

      {#if yearGoals.length === 0}
        <div class="the o-rong"><p class="mo-ta">Chưa có mục tiêu nào. Bấm “+ Mục tiêu năm” để bắt đầu.</p></div>
      {/if}
    </div>
  </div>
</section>

{#if dialogOpen}
  <Dialog id="o-them-muc-tieu" title={editId ? 'Sửa mục tiêu' : 'Thêm mục tiêu'} closeId="o-them-muc-tieu-dong" onClose={() => (dialogOpen = false)}>
    <div class="nhom-o">
      <label class="nhan-o" for="mt-o-tang">Tầng</label>
      <select
        id="mt-o-tang"
        class="o-dien"
        data-id="mt-o-tang"
        disabled={editId !== null}
        bind:value={fLevel}
        onchange={() => {
          if (fLevel === 'year') fParentId = null;
          else fParentId = validParents[0]?.id ?? null;
        }}
      >
        <option value="year">Mục tiêu 1 năm</option>
        <option value="quarter">Mục tiêu 3 tháng</option>
        <option value="week">Mục tiêu 1 tuần</option>
      </select>
    </div>

    {#if fLevel !== 'year'}
      <div class="nhom-o">
        <label class="nhan-o" for="mt-o-cha">Thuộc mục tiêu</label>
        <select id="mt-o-cha" class="o-dien" data-id="mt-o-cha" bind:value={fParentId}>
          {#each validParents as p (p.id)}
            <option value={p.id}>{p.title}</option>
          {/each}
        </select>
      </div>
    {/if}

    <TextField
      id="mt-o-ten"
      label="Nội dung"
      placeholder="Ví dụ: Lấy chứng chỉ AWS Cloud Practitioner"
      bind:value={fTitle}
      onkeydown={(e) => { if (e.key === 'Enter') saveGoal(); }}
    />

    {#if fError}
      <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{fError}</p>
    {/if}
    {#snippet footer()}
      {#if editId}
        <button class="nut-phu nut-nguy" style="margin-right:auto" onclick={deleteGoalDialog}>Xóa</button>
      {/if}
      <button class="nut-phu" data-id="mt-o-huy" onclick={() => (dialogOpen = false)}>Hủy</button>
      <button class="nut" data-id="mt-o-luu" onclick={saveGoal}>{editId ? 'Lưu' : 'Thêm'}</button>
    {/snippet}
  </Dialog>
{/if}
