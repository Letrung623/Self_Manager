<script lang="ts" module>
  const knownPenaltyIds = new Set<string>();
</script>

<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { flip } from 'svelte/animate';
  import { api, errorMessage } from '../lib/api';
  import {
    formatDueShort,
    formatTimeLeftChip,
    fromLocalDateAndTime,
    quadrantLabel,
    toLocalInputDate,
    toLocalInputTime
  } from '../lib/format';
  import { closeOrAsk, dismissOutside } from '../lib/dismiss';
  import { isBelowMiddle, placeAfter, placeStep } from '../lib/reorder';
  import { askConfirm, showToast } from '../lib/uiState.svelte';
  import type { Penalty, Quadrant, Task, TaskListResponse } from '../lib/types';
  import { fadeOut, rowIn, rowMs, rowOut, seen } from '../lib/motion';

  let {
    onPenaltyChange
  }: {
    onPenaltyChange?: (penalties: Penalty[]) => void;
  } = $props();

  let data = $state<TaskListResponse>({
    inbox: [],
    deadline: [],
    important: [],
    minor: [],
    delegated: [],
    done: [],
    done_count: 0,
    done_next: null,
    pending_penalties: []
  });

  let quickTitle = $state('');
  let doneExpanded = $state(false);
  let nowMs = $state(Date.now());
  let draggingTaskId = $state<string | null>(null);
  let draggingFromDone = $state(false);
  let dropAt = $state<{ id: string; below: boolean } | null>(null);
  let finishing = $state<string | null>(null);

  let dueDialogOpen = $state(false);
  let dueDialogTask = $state<Task | null>(null);
  let dueDialogTarget = $state<'important' | 'minor'>('important');
  let dueDialogFromDone = $state(false);
  let dueDialogDate = $state('');
  let dueDialogTime = $state('21:00');
  let dueDialogError = $state('');

  let detailOpen = $state(false);
  let detailTask = $state<Task | null>(null);
  let dtTitle = $state('');
  let dtDate = $state('');
  let dtTime = $state('');
  let dtLink = $state('');
  let dtNote = $state('');
  let dtReward = $state('');
  let dtPenalty = $state('');
  let dtDelegate = $state('');
  let detailError = $state('');

  let penaltyModalOpen = $state(false);
  let penaltyModalItems = $state<Penalty[]>([]);

  export async function reload() {
    try {
      const res = await api.taskList();
      data = res;
      nowMs = Date.now();
      onPenaltyChange?.(res.pending_penalties);
      announce(res.pending_penalties);
      // One voided by a sync, or served on the other device, leaves the window too.
      const pending = new Set(res.pending_penalties.map((p) => p.id));
      penaltyModalItems = penaltyModalItems.filter((p) => pending.has(p.id));
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  function announce(penalties: Penalty[]) {
    const fresh = penalties.filter((p) => !knownPenaltyIds.has(p.id));
    if (fresh.length === 0) return;
    for (const p of fresh) knownPenaltyIds.add(p.id);
    penaltyModalItems = penaltyModalOpen ? [...penaltyModalItems, ...fresh] : fresh;
    penaltyModalOpen = true;
  }

  onMount(() => {
    reload();
    const clock = setInterval(() => {
      nowMs = Date.now();
    }, 30000);
    let unlistenData: (() => void) | null = null;
    let unlistenPenalty: (() => void) | null = null;
    api.onEvent('data_changed', () => reload()).then((u) => (unlistenData = u));
    api
      .onEvent('penalty_created', () => reload())
      .then((u) => (unlistenPenalty = u));

    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        if (penaltyModalOpen) penaltyModalOpen = false;
        else if (dueDialogOpen) closeDue();
        else if (detailOpen) closeDetail();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => {
      clearInterval(clock);
      unlistenData?.();
      unlistenPenalty?.();
      window.removeEventListener('keydown', onKey);
    };
  });

  async function addQuickTask() {
    const trimmed = quickTitle.trim();
    if (!trimmed) return;
    quickTitle = '';
    try {
      await api.taskCreate(trimmed);
      await reload();
    } catch (e) {
      quickTitle ||= trimmed;
      showToast(errorMessage(e));
    }
  }

  async function moveTaskTo(
    task: Task,
    target: Exclude<Quadrant, 'inbox'>,
    fromDone = false
  ) {
    if (target === 'important' || target === 'minor') {
      dueDialogTask = task;
      dueDialogTarget = target;
      dueDialogFromDone = fromDone;
      dueDialogDate = toLocalInputDate(task.due_at);
      dueDialogTime = toLocalInputTime(task.due_at) || '21:00';
      dueDialogError = '';
      dueOpened = dueForm();
      dueDialogOpen = true;
      return;
    }
    try {
      const res = fromDone
        ? await api.taskRestore(task.id, target)
        : await api.taskMove(task.id, target);
      if (res.quadrant !== target) {
        showToast('Còn dưới 3 ngày nên việc vào thẳng ô Deadline');
      } else {
        showToast(`Đã chuyển sang ô ${quadrantLabel(target)}`);
      }
      await reload();
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  const dueForm = () => JSON.stringify([dueDialogDate, dueDialogTime]);
  const detailForm = () => JSON.stringify([dtTitle, dtDate, dtTime, dtLink, dtNote, dtReward, dtPenalty, dtDelegate]);
  let dueOpened = '';
  let detailOpened = '';
  const closeDue = () => closeOrAsk(dueForm() !== dueOpened, () => (dueDialogOpen = false));
  const closeDetail = () => closeOrAsk(detailForm() !== detailOpened, () => (detailOpen = false));

  async function confirmDueDialog() {
    if (!dueDialogTask) return;
    const dueMs = fromLocalDateAndTime(dueDialogDate, dueDialogTime);
    if (!dueMs) {
      dueDialogError = 'Vui lòng chọn ngày và giờ hạn chót';
      return;
    }
    if (dueMs <= Date.now()) {
      dueDialogError = 'Hạn chót phải ở tương lai';
      return;
    }
    try {
      const res = dueDialogFromDone
        ? await api.taskRestore(dueDialogTask.id, dueDialogTarget, dueMs)
        : await api.taskMove(dueDialogTask.id, dueDialogTarget, dueMs);
      dueDialogOpen = false;
      if (res.quadrant === 'deadline') {
        showToast('Còn dưới 3 ngày nên việc vào thẳng ô Deadline');
      } else {
        showToast(`Đã chuyển sang ô ${quadrantLabel(res.quadrant)}`);
      }
      await reload();
    } catch (e) {
      dueDialogError = errorMessage(e);
    }
  }

  function openDetail(task: Task) {
    detailTask = task;
    dtTitle = task.title;
    dtDate = toLocalInputDate(task.due_at);
    dtTime = toLocalInputTime(task.due_at);
    dtLink = task.link ?? '';
    dtNote = task.note ?? '';
    dtReward = task.reward ?? '';
    dtPenalty = task.penalty ?? '';
    dtDelegate = task.delegate_name ?? '';
    detailError = '';
    detailOpened = detailForm();
    detailOpen = true;
  }

  async function saveDetail() {
    if (!detailTask) return;
    const dueAt = dtDate ? fromLocalDateAndTime(dtDate, dtTime || '23:59') : null;
    try {
      await api.taskUpdate(detailTask.id, {
        title: dtTitle,
        due_at: dueAt,
        link: dtLink || null,
        note: dtNote || null,
        reward: dtReward || null,
        penalty: dtPenalty || null,
        ...(detailTask.quadrant === 'delegated' ? { delegate_name: dtDelegate || null } : {})
      });
      detailOpen = false;
      await reload();
    } catch (e) {
      detailError = errorMessage(e);
    }
  }

  function confirmDelete(target: Task) {
    askConfirm({
      title: 'Xóa việc',
      body: `Bạn chắc chắn muốn xóa “${target.title}”? Các hình phạt đã kích hoạt vẫn giữ nguyên.`,
      onConfirm: async () => {
        await api.taskDelete(target.id);
        if (detailTask?.id === target.id) detailOpen = false;
        showToast('Đã xóa việc');
        await reload();
      }
    });
  }

  function confirmDeleteDetail() {
    if (detailTask) confirmDelete(detailTask);
  }

  async function completeTask(task: Task) {
    finishing = task.id;
    try {
      await Promise.all([api.taskComplete(task.id), seen()]);
      if (task.reward) {
        showToast(`🎁 Thưởng: ${task.reward}`);
      } else {
        showToast('Đã hoàn thành việc');
      }
      await reload();
    } catch (e) {
      showToast(errorMessage(e));
    } finally {
      finishing = null;
    }
  }

  async function restoreTask(task: Task) {
    try {
      await api.taskRestore(task.id);
      showToast(`Đã trả “${task.title}” về ô ${quadrantLabel(task.completed_from)}`);
      await reload();
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function servePenalty(id: string) {
    try {
      await api.penaltyServe(id);
      penaltyModalItems = penaltyModalItems.filter((p) => p.id !== id);
      showToast('Đã ghi nhận: bạn đã chịu phạt');
      await reload();
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function loadMoreDone() {
    if (!data.done_next) return;
    try {
      const more = await api.taskList(data.done_next);
      data = {
        ...data,
        done: [...data.done, ...more.done],
        done_next: more.done_next
      };
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  function onDragStart(e: DragEvent, task: Task, fromDone = false) {
    draggingTaskId = task.id;
    draggingFromDone = fromDone;
    e.dataTransfer?.setData('text/plain', task.id);
  }

  async function onDropQuadrant(e: DragEvent, target: Exclude<Quadrant, 'inbox'>) {
    e.preventDefault();
    const id = draggingTaskId || e.dataTransfer?.getData('text/plain');
    if (!id) return;
    const all = [
      ...data.inbox,
      ...data.deadline,
      ...data.important,
      ...data.minor,
      ...data.delegated,
      ...data.done
    ];
    const task = all.find((t) => t.id === id);
    const fromDone = draggingFromDone;
    draggingTaskId = null;
    draggingFromDone = false;
    const at = dropAt;
    dropAt = null;
    if (!task) return;
    if (!fromDone && task.quadrant === target) {
      await dropInOrder(data[target], task, at);
      return;
    }
    await moveTaskTo(task, target, fromDone);
  }

  function onDragEnd() {
    draggingTaskId = null;
    draggingFromDone = false;
    dropAt = null;
  }

  function onDragOverRow(e: DragEvent, rows: Task[], over: Task) {
    e.preventDefault();
    const sameColumn = !draggingFromDone && rows.some((t) => t.id === draggingTaskId);
    if (!sameColumn || over.id === draggingTaskId) {
      dropAt = null;
      return;
    }
    const below = isBelowMiddle(e.currentTarget as Element, e.clientY);
    if (dropAt?.id !== over.id || dropAt.below !== below) dropAt = { id: over.id, below };
  }

  async function onDropInbox(e: DragEvent) {
    e.preventDefault();
    const task = draggingFromDone ? undefined : data.inbox.find((t) => t.id === draggingTaskId);
    const at = dropAt;
    onDragEnd();
    if (task) await dropInOrder(data.inbox, task, at);
  }

  async function dropInOrder(rows: Task[], task: Task, at: { id: string; below: boolean } | null) {
    if (at) await reorder(task, placeAfter(rows.map((t) => t.id), task.id, at.id, at.below));
  }

  async function reorder(task: Task, afterId: string | null | undefined) {
    if (afterId === undefined) return;
    try {
      await api.taskReorder(task.id, afterId);
    } catch (e) {
      showToast(errorMessage(e));
    }
    await reload();
  }

  async function onTitleKey(e: KeyboardEvent, rows: Task[], task: Task) {
    if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
    e.preventDefault();
    const title = e.currentTarget as HTMLElement;
    await reorder(task, placeStep(rows.map((t) => t.id), task.id, e.key === 'ArrowUp' ? -1 : 1));
    await tick();
    title.focus();
  }

  function canOpenHttp(link: string): boolean {
    const low = link.trim().toLowerCase();
    return low.startsWith('http://') || low.startsWith('https://');
  }

  const oldestPenalty = $derived(data.pending_penalties[0] ?? null);
  const extraPenaltyCount = $derived(Math.max(0, data.pending_penalties.length - 1));
</script>

<section data-page data-id="trang-actually-output" data-feature="actually-output">
  <div class="trang">
    <div class="tieu-de-trang" data-id="ao-tieu-de" data-feature="actually-output">
      <div>
        <h1>Actually Output</h1>
        <p class="mo-ta">Chỉ ghi việc có đầu ra kiểm chứng được. “Học tiếng Anh” không tính, “Học xong 3 câu giao tiếp” mới tính.</p>
      </div>
    </div>

    {#if oldestPenalty}
      <div class="dai dai-phat" data-id="dai-dang-chiu-phat" data-feature="actually-output cai-dat">
        <span class="bieu">⚡</span>
        <div class="gian">
          Đang chịu phạt: <b>{oldestPenalty.text}</b>
          <span class="nho">
            · vì {oldestPenalty.kind.startsWith('pomodoro') ? oldestPenalty.source_title : `“${oldestPenalty.source_title}” quá hạn`}
            {#if extraPenaltyCount > 0} (+{extraPenaltyCount} hình phạt khác){/if}
          </span>
        </div>
        <button
          class="nut-nho"
          data-id="nut-xem-phat"
          onclick={() => {
            penaltyModalItems = [oldestPenalty];
            penaltyModalOpen = true;
          }}
        >Chi tiết</button>
        <button
          class="nut-nho"
          data-id="nut-da-chiu-phat"
          onclick={() => servePenalty(oldestPenalty.id)}
        >✓ Đã chịu phạt</button>
      </div>
    {/if}

    <div class="ao-bo-cuc">
      <div class="ma-tran" data-id="ma-tran" data-feature="actually-output">
        {#each [
          { key: 'deadline', id: 'o-deadline', cls: 'mt-deadline', title: 'Deadline', hint: 'Kéo việc vào đây', tasks: data.deadline },
          { key: 'important', id: 'o-quan-trong', cls: 'mt-quan-trong', title: 'Quan trọng', hint: 'Kéo vào đây · sẽ hỏi hạn chót', tasks: data.important },
          { key: 'minor', id: 'o-khong-qt', cls: 'mt-khong-qt', title: 'Không quan trọng lắm', hint: 'Kéo vào đây · sẽ hỏi hạn chót', tasks: data.minor },
          { key: 'delegated', id: 'o-nho', cls: 'mt-nho', title: 'Nhờ người khác', hint: 'Kéo việc vào đây', tasks: data.delegated }
        ] as quad}
          <div
            class="o-ma-tran {quad.cls}"
            role="region"
            aria-label={quad.title}
            data-id={quad.id}
            data-feature="actually-output"
            ondragover={(e) => e.preventDefault()}
            ondrop={(e) => onDropQuadrant(e, quad.key as Exclude<Quadrant, 'inbox'>)}
          >
            <div class="o-ma-tran-dau">
              <span class="vach"></span>
              <h3>{quad.title}</h3>
              <span class="dem">{quad.tasks.length}</span>
            </div>

            {#each quad.tasks as task (task.id)}
              <div
                class="the-viec"
                class:qua-han={task.overdue}
                class:vua-xong={finishing === task.id}
                class:dang-keo={draggingTaskId === task.id}
                class:chen-tren={dropAt?.id === task.id && !dropAt.below}
                class:chen-duoi={dropAt?.id === task.id && dropAt.below}
                draggable="true"
                role="group"
                data-id={task.id}
                aria-describedby={task.note ? `ghi-chu-${task.id}` : undefined}
                ondragstart={(e) => onDragStart(e, task, false)}
                ondragend={onDragEnd}
                ondragover={(e) => onDragOverRow(e, quad.tasks, task)}
                animate:flip={{ duration: rowMs(quad.tasks.length) }}
                in:rowIn={quad.tasks.length}
                out:rowOut={quad.tasks.length}
              >
                <span class="tay-nam" title="Kéo để đổi thứ tự hoặc đổi ô">⋮⋮</span>
                <input
                  type="checkbox"
                  class="o-tick"
                  title="Đánh dấu xong"
                  onchange={() => completeTask(task)}
                />
                <div class="noi">
                  <button
                    class="ten-viec"
                    aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown"
                    onkeydown={(e) => onTitleKey(e, quad.tasks, task)}
                    onclick={() => openDetail(task)}
                  ><span class="gach-xong">{task.title}</span></button>
                  <div class="phu">
                    {#if task.overdue}
                      <span class="chip chip-do">Quá hạn</span>
                    {/if}
                    {#if task.note}
                      <span aria-hidden="true">📝</span>
                    {/if}
                    {#if task.reward}
                      <span title="Có thưởng">🎁</span>
                    {/if}
                    {#if task.penalty}
                      <span title="Có phạt">⚡</span>
                    {/if}
                    {#if task.delegate_name}
                      <span>👤 {task.delegate_name}</span>
                    {/if}
                    {#if task.due_at !== null}
                      <span>⏰ {formatDueShort(task.due_at)}</span>
                      {#if quad.key === 'deadline' && !task.overdue}
                        {@const left = formatTimeLeftChip(task.due_at, nowMs)}
                        {#if left}
                          <span class="chip">{left}</span>
                        {/if}
                      {/if}
                    {/if}
                    {#if task.auto_pushed_from}
                      <span class="chip">↪ tự đẩy từ {quadrantLabel(task.auto_pushed_from)}</span>
                    {/if}
                  </div>
                  <div class="chuyen-o">
                    <button class="nen-deadline" title="Chuyển sang Deadline" onclick={() => moveTaskTo(task, 'deadline')}></button>
                    <button class="nen-quan-trong" title="Chuyển sang Quan trọng" onclick={() => moveTaskTo(task, 'important')}></button>
                    <button class="nen-khong-qt" title="Chuyển sang Không quan trọng lắm" onclick={() => moveTaskTo(task, 'minor')}></button>
                    <button class="nen-nho" title="Chuyển sang Nhờ người khác" onclick={() => moveTaskTo(task, 'delegated')}></button>
                  </div>
                </div>
<button
                  class="nut-xoa"
                  data-id="nut-xoa-{task.id}"
                  title="Xóa việc"
                  aria-label="Xóa “{task.title}”"
                  onclick={() => confirmDelete(task)}
                ><svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v3"/></svg></button>
                {#if task.note}
                  <div class="ghi-chu-noi" role="tooltip" id={`ghi-chu-${task.id}`}>{task.note}</div>
                {/if}
              </div>
            {/each}

            <div class="goi-y-tha">{quad.hint}</div>
          </div>
        {/each}
      </div>

      <aside class="cot-nhap" data-id="cot-nhap-nhanh" data-feature="actually-output">
        <div class="the">
          <h3>Nhập nhanh</h3>
          <p class="nho" style="margin:2px 0 12px">Gõ tên việc, rồi kéo vào ô phù hợp.</p>
          <div class="hang" style="flex-wrap:nowrap">
            <input
              class="o-dien"
              placeholder="Ví dụ: Gửi CV thực tập FPT"
              data-id="o-nhap-nhanh"
              bind:value={quickTitle}
              onkeydown={(e) => {
                if (e.key === 'Enter') addQuickTask();
              }}
            />
            <button
              class="nut"
              style="padding:9px 13px"
              data-id="nut-them-nhanh"
              onclick={addQuickTask}
            >＋</button>
          </div>
          <div
            class="danh-sach-manh"
            role="list"
            aria-label="Việc chờ xếp ô"
            ondragover={(e) => e.preventDefault()}
            ondrop={onDropInbox}
          >
            {#each data.inbox as item (item.id)}
              <div
                class="manh-nhap"
                class:dang-keo={draggingTaskId === item.id}
                class:chen-tren={dropAt?.id === item.id && !dropAt.below}
                class:chen-duoi={dropAt?.id === item.id && dropAt.below}
                draggable="true"
                role="group"
                data-id={item.id}
                ondragstart={(e) => onDragStart(e, item, false)}
                ondragend={onDragEnd}
                ondragover={(e) => onDragOverRow(e, data.inbox, item)}
                animate:flip={{ duration: rowMs(data.inbox.length) }}
                in:rowIn={data.inbox.length}
                out:rowOut={data.inbox.length}
              >
                <span class="tay-nam" title="Kéo để đổi thứ tự hoặc đổi ô">⋮⋮</span>
                <div style="flex:1;min-width:0">
                  <button
                    class="ten-viec"
                    aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown"
                    onkeydown={(e) => onTitleKey(e, data.inbox, item)}
                    onclick={() => openDetail(item)}
                  >{item.title}</button>
                  <div class="chuyen-o">
                    <button class="nen-deadline" title="Chuyển sang Deadline" onclick={() => moveTaskTo(item, 'deadline')}></button>
                    <button class="nen-quan-trong" title="Chuyển sang Quan trọng" onclick={() => moveTaskTo(item, 'important')}></button>
                    <button class="nen-khong-qt" title="Chuyển sang Không quan trọng lắm" onclick={() => moveTaskTo(item, 'minor')}></button>
                    <button class="nen-nho" title="Chuyển sang Nhờ người khác" onclick={() => moveTaskTo(item, 'delegated')}></button>
                  </div>
                </div>
                <button
                  class="nut-xoa"
                  data-id="nut-xoa-{item.id}"
                  title="Xóa việc"
                  aria-label="Xóa “{item.title}”"
                  onclick={() => confirmDelete(item)}
                ><svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v3"/></svg></button>
              </div>
            {/each}
          </div>
        </div>
      </aside>
    </div>

    <section class="khu-da-xong" data-id="khu-da-xong" data-feature="actually-output">
      <button
        class="khu-da-xong-dau"
        data-id="nut-mo-da-xong"
        onclick={() => (doneExpanded = !doneExpanded)}
      >
        <span class="chip chip-xanh">✓ {data.done_count}</span>
        <h3>Những việc đã xong</h3>
        <span class="nho">Bấm để mở · kéo lên lại hoặc Hoàn lại</span>
        <span>{doneExpanded ? '▴' : '▾'}</span>
      </button>
      {#if doneExpanded}
        <div data-id="khu-da-xong-noi-dung">
          {#each data.done as task (task.id)}
            <div
              class="dong-xong"
              draggable="true"
              role="group"
              data-id={task.id}
              ondragstart={(e) => onDragStart(e, task, true)}
              ondragend={onDragEnd}
            >
              <input
                type="checkbox"
                class="o-tick"
                checked
                onchange={() => restoreTask(task)}
              />
              <span class="ten">{task.title}</span>
              {#if task.completed_from}
                <span class="chip an-dt">từ {quadrantLabel(task.completed_from)}</span>
              {/if}
              <button class="nut-nho" onclick={() => restoreTask(task)}>↩ Hoàn lại</button>
              <button
                class="nut-xoa"
                data-id="nut-xoa-{task.id}"
                title="Xóa việc"
                aria-label="Xóa “{task.title}”"
                onclick={() => confirmDelete(task)}
              ><svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v3"/></svg></button>
            </div>
          {/each}
          {#if data.done_next}
            <div style="padding:10px 18px;border-top:1px solid var(--vien);text-align:center">
              <button class="nut-nho" onclick={loadMoreDone}>Xem thêm việc đã xong</button>
            </div>
          {/if}
        </div>
      {/if}
    </section>
  </div>
</section>

{#if dueDialogOpen}
  <div class="o-bat-len" out:fadeOut data-id="o-chon-han" role="presentation" use:dismissOutside={closeDue}>
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-chon-han-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-chon-han-tieu-de">Chọn hạn chót</h2>
        <button class="nut-icon" data-id="o-chon-han-dong" onclick={closeDue}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <p class="mo-ta">
          Việc ở ô <b>Quan trọng</b> và <b>Không quan trọng lắm</b> bắt buộc có hạn chót. Còn 3 ngày tới hạn mà chưa xong, việc sẽ tự nhảy sang ô Deadline.
        </p>
        <div class="luoi luoi-2">
          <div class="nhom-o">
            <label class="nhan-o" for="o-han-ngay">Ngày</label>
            <input id="o-han-ngay" type="date" class="o-dien" data-id="o-han-ngay" bind:value={dueDialogDate} />
          </div>
          <div class="nhom-o">
            <label class="nhan-o" for="o-han-gio">Giờ (24h)</label>
            <input id="o-han-gio" type="time" class="o-dien" data-id="o-han-gio" bind:value={dueDialogTime} />
          </div>
        </div>
        {#if dueDialogError}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{dueDialogError}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" data-id="o-chon-han-huy" onclick={() => (dueDialogOpen = false)}>Hủy</button>
        <button class="nut" data-id="o-chon-han-xong" onclick={confirmDueDialog}>Đưa vào ô</button>
      </div>
    </div>
  </div>
{/if}

{#if detailOpen && detailTask}
  <div class="o-bat-len" out:fadeOut data-id="o-chi-tiet-viec" role="presentation" use:dismissOutside={closeDetail}>
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-chi-tiet-viec-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-chi-tiet-viec-tieu-de">Chi tiết việc</h2>
        <button class="nut-icon" data-id="o-chi-tiet-viec-dong" onclick={closeDetail}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <div class="nhom-o">
          <label class="nhan-o" for="ct-ten">Tên việc</label>
          <input id="ct-ten" class="o-dien" data-id="ct-ten" bind:value={dtTitle} />
        </div>
        <div class="luoi luoi-2">
          <div class="nhom-o">
            <label class="nhan-o" for="ct-han-ngay">Hạn chót</label>
            <input id="ct-han-ngay" type="date" class="o-dien" data-id="ct-han-ngay" bind:value={dtDate} />
          </div>
          <div class="nhom-o">
            <label class="nhan-o" for="ct-han-gio">Giờ</label>
            <input id="ct-han-gio" type="time" class="o-dien" data-id="ct-han-gio" bind:value={dtTime} />
          </div>
        </div>
        {#if detailTask.quadrant === 'delegated'}
          <div class="nhom-o">
            <label class="nhan-o" for="ct-nho-ai">Nhờ ai</label>
            <input id="ct-nho-ai" class="o-dien" data-id="ct-nho-ai" placeholder="Tên người nhận việc" bind:value={dtDelegate} />
          </div>
        {/if}
        <div class="nhom-o">
          <label class="nhan-o" for="ct-link">Địa chỉ / Link</label>
          <div class="hang" style="flex-wrap:nowrap">
            <input id="ct-link" class="o-dien" data-id="ct-link" bind:value={dtLink} />
            {#if detailTask.link && canOpenHttp(detailTask.link)}
              <button
                class="nut-nho"
                onclick={async () => {
                  try {
                    await api.taskOpenLink(detailTask!.id);
                  } catch (e) {
                    showToast(errorMessage(e));
                  }
                }}
              >Mở</button>
            {/if}
          </div>
        </div>
        <div class="nhom-o">
          <label class="nhan-o" for="ct-ghi-chu">Ghi chú</label>
          <textarea id="ct-ghi-chu" class="o-dien" data-id="ct-ghi-chu" bind:value={dtNote}></textarea>
        </div>
        <div class="luoi luoi-2">
          <div class="nhom-o">
            <label class="nhan-o" for="ct-thuong">🎁 Thưởng nếu xong</label>
            <input id="ct-thuong" class="o-dien" data-id="ct-thuong" bind:value={dtReward} />
          </div>
          <div class="nhom-o">
            <label class="nhan-o" for="ct-phat">⚡ Phạt nếu trễ</label>
            <input id="ct-phat" class="o-dien" data-id="ct-phat" placeholder="Để trống nếu không phạt" bind:value={dtPenalty} />
          </div>
        </div>
        {#if detailError}
          <p class="nho" style="color:var(--nguy-hiem);font-weight:700">{detailError}</p>
        {/if}
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu nut-nguy" style="margin-right:auto" data-id="ct-xoa" onclick={confirmDeleteDetail}>Xóa</button>
        <button class="nut" data-id="ct-luu" onclick={saveDetail}>Lưu</button>
      </div>
    </div>
  </div>
{/if}

{#if penaltyModalOpen && penaltyModalItems.length > 0}
  {@const p0 = penaltyModalItems[0]}
  <div class="o-bat-len" out:fadeOut data-id="o-phat-kich-hoat" role="presentation" use:dismissOutside={() => (penaltyModalOpen = false)}>
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-phat-kich-hoat-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-phat-kich-hoat-tieu-de">⚡ Hình phạt đã kích hoạt</h2>
        <button class="nut-icon" data-id="o-phat-kich-hoat-dong" onclick={() => (penaltyModalOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <div class="dai dai-phat" data-id="pk-viec">
          <span class="bieu">!</span>
          <div class="gian">
            {#if p0.due_at}
              “{p0.source_title}” đã quá hạn lúc <b>{formatDueShort(p0.due_at)}</b>.
            {:else}
              {p0.source_title}
            {/if}
          </div>
        </div>
        <div class="nhom-o">
          <span class="nhan-o">Hình phạt của bạn</span>
          <div class="the" style="padding:14px;font-size:calc(17px * var(--ti-chu));font-weight:700" data-id="pk-noi-dung">{p0.text}</div>
          {#if penaltyModalItems.length > 1}
            <span class="nho">Còn {penaltyModalItems.length - 1} hình phạt nữa.</span>
          {/if}
        </div>
        <p class="nho">Phạt chỉ kích hoạt 1 lần cho việc này, tới khi bạn làm xong hoặc tự xóa việc.</p>
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" data-id="pk-de-sau" onclick={() => (penaltyModalOpen = false)}>Để sau</button>
        <button class="nut" data-id="pk-da-chiu" onclick={() => servePenalty(p0.id)}>Đã chịu phạt</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .nut-xoa {
    flex: none;
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border: var(--day-vien) var(--kieu-vien) transparent;
    border-radius: calc(8px * var(--ti-bo));
    background: transparent;
    color: var(--nguy-hiem);
    cursor: pointer;
  }
  .nut-xoa:hover,
  .nut-xoa:focus-visible {
    background: var(--o-deadline-nhat);
    border-color: var(--nguy-hiem);
  }
  .the-viec:focus-within .chuyen-o,
  .manh-nhap:focus-within .chuyen-o {
    display: flex;
  }
  .the-viec,
  .manh-nhap {
    position: relative;
  }
  .dang-keo {
    opacity: 0.4;
  }
  .chen-tren::before,
  .chen-duoi::after {
    content: '';
    position: absolute;
    left: 4px;
    right: 4px;
    height: 3px;
    border-radius: 99px;
    background: var(--chu);
    pointer-events: none;
  }
  .chen-tren::before {
    top: -7px;
  }
  .chen-duoi::after {
    bottom: -7px;
  }
  .ghi-chu-noi {
    position: absolute;
    left: 10px;
    right: 10px;
    top: calc(100% + 6px);
    z-index: 20;
    padding: 9px 11px;
    border-radius: calc(10px * var(--ti-bo));
    background: var(--chu);
    color: var(--be-mat);
    font-size: calc(12.5px * var(--ti-chu));
    line-height: 1.45;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    max-height: 180px;
    overflow: auto;
    box-shadow: var(--bong-lon);
    visibility: hidden;
    opacity: 0;
    transition: opacity 0.12s ease 0.25s;
    pointer-events: none;
  }
  .the-viec:hover .ghi-chu-noi {
    visibility: visible;
    opacity: 1;
  }
</style>
