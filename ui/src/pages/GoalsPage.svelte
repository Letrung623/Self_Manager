<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '../lib/api';
  import { askConfirm, showToast } from '../lib/uiState.svelte';
  import type { Goal } from '../lib/types';
  import { fadeOut } from '../lib/motion';

  let {
    onGoalToRoadmap
  }: {
    onGoalToRoadmap?: (title: string) => void;
  } = $props();

  let goals = $state<Goal[]>([]);

  let dialogOpen = $state(false);
  let editId = $state<string | null>(null);
  let fLevel = $state<'year' | 'quarter' | 'week'>('year');
  let fParentId = $state<string | null>(null);
  let fTitle = $state('');
  let fError = $state('');

  export async function reload() {
    try {
      const res = await api.goalTree();
      goals = res.goals;
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  onMount(() => {
    reload();
    let unlisten: (() => void) | null = null;
    api.onEvent('data_changed', () => reload()).then((u) => (unlisten = u));
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') dialogOpen = false;
    };
    window.addEventListener('keydown', onKey);
    return () => {
      unlisten?.();
      window.removeEventListener('keydown', onKey);
    };
  });

  function openAdd(level: 'year' | 'quarter' | 'week', parentId: string | null) {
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
        ...(editId ? { id: editId } : {}),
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

  async function toggleAchieved(g: Goal) {
    try {
      await api.goalSetAchieved(g.id, !g.achieved);
      await reload();
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  function subtreeCount(rootId: string): number {
    let ids = [rootId];
    let i = 0;
    while (i < ids.length) {
      const cur = ids[i];
      for (const g of goals) {
        if (g.parent_id === cur) ids.push(g.id);
      }
      i++;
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

  async function sendToActuallyOutput(g: Goal) {
    try {
      await api.goalToTask(g.id);
      showToast('Đã tạo việc ở Actually Output');
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  const yearGoals = $derived(goals.filter((g) => g.level === 'year'));
  const validParents = $derived.by(() => {
    if (fLevel === 'quarter') return goals.filter((g) => g.level === 'year');
    if (fLevel === 'week') return goals.filter((g) => g.level === 'quarter');
    return [];
  });
</script>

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
          <summary class="dong-muc-tieu" class:dat={yg.achieved}>
            <span class="mui-ten">▶</span>
            <input
              type="checkbox"
              class="o-tick"
              checked={yg.achieved}
              onclick={(e) => e.stopPropagation()}
              onchange={() => toggleAchieved(yg)}
            />
            <span class="tang tang-nam">1 năm</span>
            <button
              type="button"
              class="ten-viec ten"
              onclick={(e) => {
                e.preventDefault();
                e.stopPropagation();
                openEdit(yg);
              }}
            ><span class="gach-xong">{yg.title}</span></button>
            <button
              class="nut-icon"
              title="Thêm mục tiêu 3 tháng"
              onclick={(e) => {
                e.preventDefault();
                e.stopPropagation();
                openAdd('quarter', yg.id);
              }}
            >＋</button>
          </summary>

          <div class="con">
            {#each quarters as qg (qg.id)}
              {@const weeks = goals.filter((g) => g.level === 'week' && g.parent_id === qg.id)}
              <details open data-id={qg.id}>
                <summary class="dong-muc-tieu" class:dat={qg.achieved}>
                  <span class="mui-ten">▶</span>
                  <input
                    type="checkbox"
                    class="o-tick"
                    checked={qg.achieved}
                    onclick={(e) => e.stopPropagation()}
                    onchange={() => toggleAchieved(qg)}
                  />
                  <span class="tang tang-quy">3 tháng</span>
                  <button
                    type="button"
                    class="ten-viec ten"
                    onclick={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      openEdit(qg);
                    }}
                  ><span class="gach-xong">{qg.title}</span></button>
                  {#if qg.progress_percent !== null}
                    <span class="tien-do-nho an-dt">
                      <i><span style="width:{qg.progress_percent}%"></span></i>{qg.progress_percent}%
                    </span>
                  {/if}
                  <button
                    class="nut-icon"
                    title="Thêm mục tiêu tuần"
                    onclick={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      openAdd('week', qg.id);
                    }}
                  >＋</button>
                </summary>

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
  <div class="o-bat-len" out:fadeOut data-id="o-them-muc-tieu">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-them-muc-tieu-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-them-muc-tieu-tieu-de">{editId ? 'Sửa mục tiêu' : 'Thêm mục tiêu'}</h2>
        <button class="nut-icon" data-id="o-them-muc-tieu-dong" onclick={() => (dialogOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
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

        <div class="nhom-o">
          <label class="nhan-o" for="mt-o-ten">Nội dung</label>
          <input
            id="mt-o-ten"
            class="o-dien"
            placeholder="Ví dụ: Lấy chứng chỉ AWS Cloud Practitioner"
            data-id="mt-o-ten"
            bind:value={fTitle}
            onkeydown={(e) => { if (e.key === 'Enter') saveGoal(); }}
          />
        </div>

        {#if fError}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{fError}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        {#if editId}
          <button class="nut-phu nut-nguy" style="margin-right:auto" onclick={deleteGoalDialog}>Xóa</button>
        {/if}
        <button class="nut-phu" data-id="mt-o-huy" onclick={() => (dialogOpen = false)}>Hủy</button>
        <button class="nut" data-id="mt-o-luu" onclick={saveGoal}>{editId ? 'Lưu' : 'Thêm'}</button>
      </div>
    </div>
  </div>
{/if}
