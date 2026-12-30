<script lang="ts" module>
  const knownPenaltyIds = new Set<string>();
</script>

<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import { flip } from 'svelte/animate';
  import { glideTo, rowIn, rowMs, rowOut, seen } from '../lib/motion';
  import { fly } from 'svelte/transition';
  import { api, errorMessage } from '../lib/api';
  import {
    formatDueShort,
    formatTimeLeftChip,
    fromLocalDateAndTime,
    quadrantLabel,
    toLocalInputDate,
    toLocalInputTime
  } from '../lib/format';
  import { askConfirm, showToast } from '../lib/uiState.svelte';
  import type { Penalty, Task, TaskListResponse } from '../lib/types';
  import { placeStep } from '../lib/reorder';
  import BottomSheet from './BottomSheet.svelte';
  import {
    BOARDS,
    BOARD_IDS,
    DEFAULT_DUE_TIME,
    FLIP_AGAIN_MS,
    FLIP_FIRST_MS,
    HOLD_MS,
    HOLD_SLOP_PX,
    checkMove,
    dropAsksDue,
    edgeScroll,
    edgeStep,
    needsDue,
    slotAt,
    swipeBoard,
    swipeStep,
    withDragged,
    type Board,
    type Place
  } from './moveTask';

  /** The height of a row with a title and a due date, until the dragged one is in the list to be measured. */
  const ROW_PX = 72;

  const KEEP_OFFER_MS = 5000;

  let { onSwipePastEnd }: { onSwipePastEnd?: () => void } = $props();

  type Sheet =
    | { kind: 'move'; task: Task }
    | { kind: 'detail'; task: Task }
    | { kind: 'penalty'; penalty: Penalty };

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
  let chosen = $state<Board>('deadline');
  let quickTitle = $state('');
  let doneOpen = $state(false);
  let nowMs = $state(Date.now());
  let sheet = $state<Sheet | null>(null);
  let slideFrom = $state(0);

  let swipeStart: { x: number; y: number } | null = null;
  /** `held`: lifted, not moved yet. `placed`: let go, and shown where it landed until that is saved or dropped. */
  type Drag = {
    task: Task;
    phase: 'held' | 'moving' | 'placed';
    startX: number;
    x: number;
    y: number;
    at: Place | null;
    boardHeight: number;
  };
  /** A finger resting on a task in the matrix turns into a drag after HOLD_MS; moving first is a scroll
   * or a swipe. A waiting task has no timer: it is dragged as soon as the finger moves. */
  let press: { task: Task; x: number; y: number; pointer: number; timer?: ReturnType<typeof setTimeout> } | null = null;
  let drag = $state<Drag | null>(null);
  let dragPointer = -1;
  let section: HTMLElement;
  let matrix: HTMLElement;
  let list = $state<HTMLElement>();
  let reloadAfterDrag = false;
  /** The click that ends a swipe or a drag must not also open a task. A touch that moved may
   * fire no click at all, so this is a short window rather than a flag. */
  let swallowClicksUntil = 0;
  const swallowNextClick = () => (swallowClicksUntil = performance.now() + 400);
  let finishing = $state<string | null>(null);

  let mvTitle = $state('');
  let mvTarget = $state<Board>('deadline');
  let mvDate = $state('');
  let mvTime = $state(DEFAULT_DUE_TIME);
  let mvError = $state('');

  let dtTitle = $state('');
  let dtDate = $state('');
  let dtTime = $state('');
  let dtLink = $state('');
  let dtNote = $state('');
  let dtReward = $state('');
  let dtPenalty = $state('');
  let dtDelegate = $state('');
  let dtError = $state('');

  const board = $derived(BOARDS.find((b) => b.key === chosen)!);
  const tasks = $derived.by(() => {
    if (!drag?.at) return data[chosen];
    return withDragged(data[chosen], drag.task, drag.at.board === chosen ? drag.at.slot : null);
  });
  const countIn = (b: Board) =>
    drag?.at ? withDragged(data[b], drag.task, drag.at.board === b ? 0 : null).length : data[b].length;
  const oldestPenalty = $derived(data.pending_penalties[0] ?? null);

  async function reload() {
    if (drag && drag.phase !== 'placed') {
      reloadAfterDrag = true;
      return;
    }
    reloadAfterDrag = false;
    try {
      data = await api.taskList();
      nowMs = Date.now();
      announce(data.pending_penalties);
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  function announce(penalties: Penalty[]) {
    const fresh = penalties.filter((p) => !knownPenaltyIds.has(p.id));
    for (const p of fresh) knownPenaltyIds.add(p.id);
    if (fresh.length > 0 && !sheet) sheet = { kind: 'penalty', penalty: fresh[0] };
  }

  onMount(() => {
    reload();
    const clock = setInterval(() => (nowMs = Date.now()), 30000);
    let unlistenData: (() => void) | null = null;
    let unlistenPenalty: (() => void) | null = null;
    api.onEvent('data_changed', () => reload()).then((u) => (unlistenData = u));
    api.onEvent('penalty_created', () => reload()).then((u) => (unlistenPenalty = u));
    return () => {
      clearInterval(clock);
      unlistenData?.();
      unlistenPenalty?.();
    };
  });

  async function addQuick(e: SubmitEvent) {
    e.preventDefault();
    const title = quickTitle.trim();
    if (!title) return;
    quickTitle = '';
    try {
      await api.taskCreate(title);
      showToast('Đã thêm vào chờ xếp');
      await reload();
    } catch (err) {
      quickTitle ||= title;
      showToast(errorMessage(err));
    }
  }

  function showBoard(next: Board) {
    const step = BOARDS.findIndex((b) => b.key === next) - BOARDS.findIndex((b) => b.key === chosen);
    slideFrom = Math.sign(step);
    chosen = next;
  }

  function onBoardPointerDown(e: PointerEvent) {
    swipeStart = drag ? null : { x: e.clientX, y: e.clientY };
  }

  function onBoardPointerUp(e: PointerEvent) {
    if (!swipeStart) return;
    const [dx, dy] = [e.clientX - swipeStart.x, e.clientY - swipeStart.y];
    const next = swipeBoard(chosen, dx, dy);
    swipeStart = null;
    if (next) {
      swallowNextClick();
      showBoard(next);
    } else if (swipeStep(dx, dy) === 1) {
      swallowNextClick();
      onSwipePastEnd?.();
    }
  }

  function onHoldDown(e: PointerEvent, task: Task) {
    if (e.button !== 0) return;
    dropPress();
    if (drag) return;
    const timer = task.quadrant === 'inbox' ? undefined : setTimeout(pickUp, HOLD_MS);
    press = { task, x: e.clientX, y: e.clientY, pointer: e.pointerId, timer };
  }

  function dropPress() {
    if (press) clearTimeout(press.timer);
    press = null;
  }

  function pickUp() {
    if (!press) return;
    const { task, x, y, pointer } = press;
    press = null;
    swipeStart = null;
    dragPointer = pointer;
    try {
      // On the page, not the task: changing board removes the task's own element.
      section.setPointerCapture(pointer);
    } catch {
      // The pointer is already gone (released before this ran): nothing to capture.
    }
    drag = { task, phase: 'held', startX: x, x, y, at: null, boardHeight: matrix.offsetHeight };
    if (task.quadrant !== 'inbox') navigator.vibrate?.(20);
    pull = 0;
    lastFrame = 0;
    frame = requestAnimationFrame(whileHeld);
  }

  function onHoldMove(e: PointerEvent) {
    if (press && e.pointerId === press.pointer) {
      if (Math.hypot(e.clientX - press.x, e.clientY - press.y) < HOLD_SLOP_PX) return;
      if (press.timer) dropPress();
      else pickUp();
    }
    if (!drag || drag.phase === 'placed' || e.pointerId !== dragPointer) return;
    if (drag.phase === 'held' && Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < HOLD_SLOP_PX) return;
    drag.phase = 'moving';
    drag.x = e.clientX;
    drag.y = e.clientY;
    aim();
  }

  const spans = (from: number, to: number, at: number) => at >= from && at <= to;

  function tabUnder(at: Drag): Board | null {
    for (const tab of matrix.querySelectorAll<HTMLElement>('[role="tab"]')) {
      const box = tab.getBoundingClientRect();
      if (spans(box.top, box.bottom, at.y) && spans(box.left, box.right, at.x)) return tab.dataset.board as Board;
    }
    return null;
  }

  /** The page margin beside the board counts as the board: a thumb at the edge of the screen is there. */
  function overBoard(at: Drag) {
    const box = matrix.getBoundingClientRect();
    const view = section.closest('.cuon')?.getBoundingClientRect() ?? box;
    return spans(Math.max(box.top, view.top), Math.min(box.bottom, view.bottom), at.y);
  }

  /** Reads layout heights, not where the rows are drawn: they may still be sliding. */
  function slotUnder(at: Drag): number {
    if (!list) return 0;
    const heights = new Map<string, number>();
    for (const row of list.querySelectorAll<HTMLElement>('[data-row]')) heights.set(row.dataset.row!, row.offsetHeight);
    const others = data[chosen].filter((t) => t.id !== at.task.id).map((t) => heights.get(t.id) ?? 0);
    const now = tasks.findIndex((t) => t.id === at.task.id);
    const y = at.y - list.getBoundingClientRect().top;
    const space = parseFloat(getComputedStyle(list).rowGap) || 0;
    return slotAt(y, others, heights.get(at.task.id) ?? ROW_PX, space, now < 0 ? null : now);
  }

  function aim() {
    if (drag?.phase !== 'moving') return;
    const board = overBoard(drag) ? (tabUnder(drag) ?? chosen) : null;
    const slot = board === chosen ? slotUnder(drag) : 0;
    if (drag.at?.board === board && drag.at?.slot === slot) return;
    drag.at = board && { board, slot };
  }

  let frame = 0;
  let lastFrame = 0;
  /** What the finger asks to open: the board of the tab under it, or a step to the board beside this one. */
  let pull: Board | -1 | 0 | 1 = 0;
  let flipAt = 0;

  /** Runs every frame of a drag, because a finger resting at an edge sends no events. */
  function whileHeld(now: number) {
    if (!drag) return;
    frame = requestAnimationFrame(whileHeld);
    const seconds = lastFrame ? Math.min(now - lastFrame, 50) / 1000 : 0;
    lastFrame = now;
    if (drag.phase !== 'moving') return;
    const scroller = section.closest('.cuon');
    if (scroller) {
      const before = scroller.scrollTop;
      scroller.scrollTop += edgeScroll(drag.y, scroller.getBoundingClientRect()) * seconds;
      if (scroller.scrollTop !== before) aim();
    }
    const asked = pullOf(drag);
    if (asked !== pull) {
      pull = asked;
      flipAt = now + FLIP_FIRST_MS;
    } else if (pull && now >= flipAt) {
      flipAt = now + FLIP_AGAIN_MS;
      const step = pull;
      const next = typeof step === 'string' ? step : BOARDS[BOARDS.findIndex((b) => b.key === chosen) + step]?.key;
      if (next) {
        drag.at = { board: next, slot: 0 };
        showBoard(next);
        navigator.vibrate?.(10);
        tick().then(aim);
      }
    }
  }

  function pullOf(at: Drag): Board | -1 | 0 | 1 {
    if (!at.at) return 0;
    if (at.at.board !== chosen) return at.at.board;
    return tabUnder(at) ? 0 : edgeStep(at.x, at.startX, matrix.getBoundingClientRect());
  }

  function onHoldUp(e: PointerEvent) {
    if (press && e.pointerId === press.pointer) dropPress();
    if (!drag || drag.phase === 'placed' || e.pointerId !== dragPointer) return;
    cancelAnimationFrame(frame);
    swallowNextClick();
    const { task, at } = drag;
    if (!at) {
      goHome();
      return;
    }
    drag.phase = 'placed';
    if (at.board !== task.quadrant) dropOn(task, at.board);
    else if (data[at.board][at.slot]?.id === task.id) letGo();
    else reorder(task, afterIn(at)).then(letGo);
  }

  function onHoldCancel(e: PointerEvent) {
    if (press && e.pointerId === press.pointer) dropPress();
    if (!drag || drag.phase === 'placed' || e.pointerId !== dragPointer) return;
    cancelAnimationFrame(frame);
    goHome();
  }

  /** The task that will stand before a dropped one; null for the first place. */
  const afterIn = (at: Place) => data[at.board].filter((t) => t.id !== drag?.task.id)[at.slot - 1]?.id ?? null;

  function letGo() {
    drag = null;
    if (reloadAfterDrag) reload();
  }

  /** A task that was not dropped anywhere stays in its board, so show that board again. */
  function goHome() {
    const home = drag?.task.quadrant;
    letGo();
    if (home && home !== 'inbox') showBoard(home);
  }

  /** Where the lifted card glides to: the gap in the list, or back to the waiting task. */
  function landing(card: HTMLElement): { x: number; y: number } | null {
    const row = list?.querySelector<HTMLElement>(`[data-row="${card.dataset.of}"]`);
    if (row && list) {
      const box = matrix.getBoundingClientRect();
      const top = list.getBoundingClientRect().top + row.offsetTop;
      return { x: box.left + box.width / 2, y: top + row.offsetHeight / 2 };
    }
    const chip = section.querySelector(`[data-id="cho-xep-${card.dataset.of}"]`)?.getBoundingClientRect();
    return chip ? { x: chip.left + chip.width / 2, y: chip.top + chip.height / 2 } : null;
  }

  /** Keeps the page still under a held task. It has to listen from the start and without `passive`,
   * and on the task itself: a touch goes on reporting to the element it began on, even one no longer in the page. */
  function keepFromScrolling(node: HTMLElement) {
    node.addEventListener('touchmove', (e) => drag && e.cancelable && e.preventDefault(), { passive: false });
  }

  onDestroy(() => {
    dropPress();
    cancelAnimationFrame(frame);
  });

  async function onTitleKey(e: KeyboardEvent, task: Task) {
    if (!e.altKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
    e.preventDefault();
    const title = e.currentTarget as HTMLElement;
    await reorder(task, placeStep(tasks.map((t) => t.id), task.id, e.key === 'ArrowUp' ? -1 : 1));
    await tick();
    title.focus();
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

  function onClickCapture(e: MouseEvent) {
    if (performance.now() > swallowClicksUntil) return;
    e.stopPropagation();
    e.preventDefault();
  }

  async function dropOn(task: Task, target: Board) {
    if (dropAsksDue(target, task.due_at, Date.now())) {
      openMove(task, target);
      return;
    }
    try {
      await moveTo(task, target);
    } catch (e) {
      showToast(errorMessage(e));
      goHome();
    }
  }

  /** Moves a task to the place it was dropped in, or to the end of the board when it was not dragged there. */
  async function moveTo(task: Task, target: Board, dueAt?: number) {
    const place = drag?.at?.board === target ? drag.at : null;
    const after = place && data[target].length > 0 ? afterIn(place) : undefined;
    const back = target === task.quadrant ? placeOf(task) : after;
    const pushed = dropAsksDue(target, dueAt ?? task.due_at, Date.now());
    const res = await api.taskMove(task.id, target, dueAt, pushed ? undefined : (after ?? undefined));
    if (after === null && res.quadrant === target) await api.taskReorder(task.id, null);
    sheet = null;
    if (res.quadrant === target) showToast(`Đã xếp vào ô ${quadrantLabel(target)}`);
    else tellPushed(task, target, back);
    await reload();
    letGo();
    if (res.quadrant !== 'inbox') showBoard(res.quadrant);
  }

  /** The task before this one in its board, to put it back there. */
  function placeOf(task: Task) {
    const column = data[task.quadrant];
    return column[column.findIndex((t) => t.id === task.id) - 1]?.id ?? null;
  }

  function tellPushed(task: Task, board: Board, after: string | null | undefined) {
    showToast('Còn dưới 3 ngày nên việc vào thẳng ô Deadline', KEEP_OFFER_MS, {
      label: 'Hủy',
      run: async () => {
        try {
          await api.taskKeepInBoard(task.id, after);
          showToast(`Đã giữ việc ở ô ${quadrantLabel(board)}`);
          await reload();
          showBoard(board);
        } catch (e) {
          showToast(errorMessage(e));
        }
      }
    });
  }

  const mvForm = () => JSON.stringify([mvTitle, mvTarget, mvDate, mvTime]);
  const dtForm = () => JSON.stringify([dtTitle, dtDate, dtTime, dtLink, dtNote, dtReward, dtPenalty, dtDelegate]);
  let formOpened = '';

  function openMove(task: Task, target?: Board) {
    mvTitle = task.title;
    mvTarget = target ?? (task.quadrant === 'inbox' ? chosen : task.quadrant);
    mvDate = toLocalInputDate(task.due_at);
    mvTime = toLocalInputTime(task.due_at) || DEFAULT_DUE_TIME;
    mvError = '';
    formOpened = mvForm();
    sheet = { kind: 'move', task };
  }

  async function saveMove(task: Task) {
    const title = mvTitle.trim();
    if (!title) {
      mvError = 'Hãy nhập tên việc';
      return;
    }
    const check = checkMove(mvTarget, mvDate, mvTime, task.due_at, Date.now());
    if (!check.ok) {
      mvError = check.error;
      return;
    }
    try {
      if (title !== task.title) await api.taskUpdate(task.id, { title });
      await moveTo(task, mvTarget, check.dueAt);
    } catch (e) {
      mvError = errorMessage(e);
    }
  }

  function closeMove() {
    sheet = null;
    if (drag) goHome();
  }

  function openDetail(task: Task) {
    dtTitle = task.title;
    dtDate = toLocalInputDate(task.due_at);
    dtTime = toLocalInputTime(task.due_at);
    dtLink = task.link ?? '';
    dtNote = task.note ?? '';
    dtReward = task.reward ?? '';
    dtPenalty = task.penalty ?? '';
    dtDelegate = task.delegate_name ?? '';
    dtError = '';
    formOpened = dtForm();
    sheet = { kind: 'detail', task };
  }

  async function saveDetail(task: Task) {
    const dueAt = dtDate ? fromLocalDateAndTime(dtDate, dtTime || DEFAULT_DUE_TIME) : null;
    const after = placeOf(task);
    try {
      const res = await api.taskUpdate(task.id, {
        title: dtTitle,
        due_at: dueAt,
        link: dtLink || null,
        note: dtNote || null,
        reward: dtReward || null,
        penalty: dtPenalty || null,
        ...(task.quadrant === 'delegated' ? { delegate_name: dtDelegate || null } : {})
      });
      sheet = null;
      if (res.quadrant !== task.quadrant) tellPushed(task, task.quadrant as Board, after);
      await reload();
    } catch (e) {
      dtError = errorMessage(e);
    }
  }

  function deleteTask(task: Task) {
    askConfirm({
      title: 'Xóa việc',
      body: `Bạn chắc chắn muốn xóa “${task.title}”? Các hình phạt đã kích hoạt vẫn giữ nguyên.`,
      onConfirm: async () => {
        await api.taskDelete(task.id);
        sheet = null;
        letGo();
        showToast('Đã xóa việc');
        await reload();
      }
    });
  }

  async function openLink(task: Task) {
    try {
      await api.taskOpenLink(task.id);
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function complete(task: Task) {
    finishing = task.id;
    try {
      await Promise.all([api.taskComplete(task.id), seen()]);
      showToast(task.reward ? `🎁 Thưởng: ${task.reward}` : `Xong! “${task.title}”`);
      await reload();
    } catch (e) {
      showToast(errorMessage(e));
    } finally {
      finishing = null;
    }
  }

  async function restore(task: Task) {
    try {
      await api.taskRestore(task.id);
      showToast(`Đã trả “${task.title}” về ô ${quadrantLabel(task.completed_from)}`);
      await reload();
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function loadMoreDone() {
    if (!data.done_next) return;
    try {
      const more = await api.taskList(data.done_next);
      data = { ...data, done: [...data.done, ...more.done], done_next: more.done_next };
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function servePenalty(penalty: Penalty) {
    try {
      await api.penaltyServe(penalty.id);
      sheet = null;
      showToast('Đã ghi nhận: bạn đã chịu phạt');
      await reload();
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  function penaltyReason(p: Penalty): string {
    return p.kind.startsWith('pomodoro') ? p.source_title : `“${p.source_title}” quá hạn`;
  }

  function canOpenHttp(link: string | null): boolean {
    const low = (link ?? '').trim().toLowerCase();
    return low.startsWith('http://') || low.startsWith('https://');
  }
</script>

<section
  class="trang-dt"
  data-page
  data-id="trang-hom-nay"
  data-feature="actually-output"
  role="group"
  aria-label="Actually Output"
  bind:this={section}
  onclickcapture={onClickCapture}
  onpointermove={onHoldMove}
  onpointerup={onHoldUp}
  onpointercancel={onHoldCancel}
  oncontextmenu={(e) => (press || drag) && e.preventDefault()}
>
  <div class="tieu-de"><h1>Actually Output</h1><p>Chỉ ghi việc có đầu ra kiểm chứng được.</p></div>

  {#if oldestPenalty}
    <button
      class="phat"
      data-id="the-dang-chiu-phat"
      onclick={() => (sheet = { kind: 'penalty', penalty: oldestPenalty })}
    >
      <span>⚡</span>
      <span class="g">
        Đang chịu phạt: <b>{oldestPenalty.text}</b>
        {#if data.pending_penalties.length > 1}
          <small>(+{data.pending_penalties.length - 1} hình phạt khác)</small>
        {/if}
      </span>
      <span class="mui">›</span>
    </button>
  {/if}

  <div
    class="ma-tran"
    class:dang-keo={drag?.phase === 'moving'}
    class:tha-vao={drag?.phase === 'moving' && drag.at?.board === chosen}
    style="--m:{board.color};--mn:{board.light}"
    style:min-height={drag ? `${drag.boardHeight}px` : null}
    bind:this={matrix}
    data-id="khu-ma-tran"
    data-own-swipe
    role="group"
    aria-label="Các ô việc, vuốt trái hoặc phải để đổi ô"
    onpointerdown={onBoardPointerDown}
    onpointerup={onBoardPointerUp}
    onpointercancel={() => (swipeStart = null)}
  >
    <div class="phan-o" role="tablist" data-id="chuyen-o">
      {#each BOARDS as b (b.key)}
        <button
          role="tab"
          aria-selected={b.key === chosen}
          class:chon={b.key === chosen}
          class:tha-vao={drag?.phase === 'moving' && drag.at?.board === b.key}
          style="--mau:{b.color}"
          data-id="tab-o-{BOARD_IDS[b.key]}"
          data-board={b.key}
          onclick={() => showBoard(b.key)}
        ><i>{countIn(b.key)}</i>{b.short}</button>
      {/each}
    </div>
    <div class="dau-o"><h2>{board.label}</h2><span>{tasks.length} việc</span></div>
    {#key chosen}
    <div class="ds-viec" data-id="ds-viec" bind:this={list} in:fly={{ x: slideFrom * 40, duration: slideFrom ? 160 : 0 }}>
      {#each tasks as task (task.id)}
        <div
          class="viec"
          class:nhac-len={drag?.phase === 'held' && drag.task.id === task.id}
          class:dang-keo={drag?.phase === 'moving' && drag.task.id === task.id}
          style="--mau:{board.color}"
          data-id="viec-{task.id}"
          data-row={task.id}
          class:vua-xong={finishing === task.id}
          animate:flip={{ duration: rowMs(tasks.length) }}
          in:rowIn={tasks.length}
          out:rowOut={tasks.length}
          use:keepFromScrolling
          onpointerdown={(e) => onHoldDown(e, task)}
          role="group"
          aria-label={task.title}
        >
          <button class="hop" data-id="nut-xong-{task.id}" aria-label="Đánh dấu xong “{task.title}”" onclick={() => complete(task)}><span></span></button>
          <button class="noi" data-id="mo-viec-{task.id}" onclick={() => openDetail(task)} onkeydown={(e) => onTitleKey(e, task)}>
            <span class="ten"><span class="gach-xong">{task.title}</span></span>
            <span class="meta">
              {#if task.overdue}<span class="chip-dt do">Quá hạn</span>{/if}
              {#if task.penalty}<span title="Có phạt">⚡</span>{/if}
              {#if task.reward}<span title="Có thưởng">🎁</span>{/if}
              {#if task.due_at !== null}
                <span>⏰ {formatDueShort(task.due_at)}</span>
                {#if chosen === 'deadline' && !task.overdue}
                  {@const left = formatTimeLeftChip(task.due_at, nowMs)}
                  {#if left}<span class="chip-dt">{left}</span>{/if}
                {/if}
              {/if}
              {#if task.delegate_name}<span class="chip-dt">👤 {task.delegate_name}</span>{/if}
              {#if task.auto_pushed_from}<span>↪ tự đẩy từ {quadrantLabel(task.auto_pushed_from)}</span>{/if}
            </span>
          </button>
          <button class="them" data-id="nut-chuyen-{task.id}" aria-label="Chuyển ô" onclick={() => openMove(task)}>⋯</button>
        </div>
      {:else}
        <div class="rong">Ô này trống. Thêm việc ở Nhập nhanh nhé.</div>
      {/each}
    </div>
    {/key}
  </div>

  <div class="the-dt nhap-nhanh" data-id="khoi-nhap-nhanh">
    <div class="hang-dau"><h3>Nhập nhanh</h3><span>chạm để chọn ô, hoặc kéo lên ô</span></div>
    <form class="nhap" onsubmit={addQuick}>
      <input
        class="o"
        placeholder="Ví dụ: Gửi CV thực tập FPT"
        autocomplete="off"
        aria-label="Tên việc mới"
        data-id="o-nhap-nhanh"
        bind:value={quickTitle}
      />
      <button class="nut" aria-label="Thêm việc" data-id="nut-them-nhanh">＋</button>
    </form>
    {#if data.inbox.length > 0}
      <div class="cho-xep" data-id="ds-cho-xep" data-own-swipe>
        {#each data.inbox as item (item.id)}
          <button
            data-id="cho-xep-{item.id}"
            class:dang-keo={drag?.task.id === item.id}
            onclick={() => openMove(item)}
            onpointerdown={(e) => onHoldDown(e, item)}
          >{item.title}</button>
        {/each}
      </div>
    {/if}
  </div>

  {#if drag?.phase === 'moving'}
    <div
      class="bong-keo"
      data-id="bong-keo"
      data-of={drag.task.id}
      style="left:{drag.x}px;top:{drag.y}px"
      aria-hidden="true"
      out:glideTo={landing}
    >{drag.task.title}</div>
  {/if}

  <button class="da-xong" data-id="nut-da-xong" aria-expanded={doneOpen} onclick={() => (doneOpen = !doneOpen)}>
    <span>✓ Đã xong <span class="so-xong">{data.done_count}</span></span>
    <span>{doneOpen ? '▴' : '▾'}</span>
  </button>
  {#if doneOpen}
    <div class="ds-viec" data-id="ds-da-xong">
      {#each data.done as task (task.id)}
        {@const from = BOARDS.find((b) => b.key === task.completed_from)}
        <div class="viec xong" style="--mau:{from?.color ?? 'var(--xam)'}" data-id="viec-xong-{task.id}">
          <span class="hop-xong">✓</span>
          <div class="noi tinh">
            <span class="ten">{task.title}</span>
            {#if from}<span class="meta">từ {from.label}</span>{/if}
          </div>
          <button class="nut-phu hoan" data-id="nut-hoan-{task.id}" onclick={() => restore(task)}>↩ Hoàn</button>
          <button class="xoa-xong" data-id="nut-xoa-{task.id}" aria-label="Xóa “{task.title}”" onclick={() => deleteTask(task)}><svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v3"/></svg></button>
        </div>
      {:else}
        <div class="rong">Chưa có việc nào xong.</div>
      {/each}
      {#if data.done_next}
        <button class="nut-phu" data-id="nut-xem-them-da-xong" onclick={loadMoreDone}>Xem thêm</button>
      {/if}
    </div>
  {/if}
</section>

{#if sheet?.kind === 'move'}
  {@const task = sheet.task}
  <BottomSheet
    id="sheet-chuyen-o"
    title={task.quadrant === 'inbox' ? 'Xếp vào ô nào?' : 'Chuyển sang ô nào?'}
    onClose={closeMove}
    dirty={() => mvForm() !== formOpened}
  >
    <div>
      <label class="nhan-o" for="s-ten">Tên việc</label>
      <input class="o" id="s-ten" data-id="s-ten" placeholder="Có đầu ra kiểm chứng được" bind:value={mvTitle} />
    </div>
    <div>
      <span class="nhan-o">Ô</span>
      <div class="chon-o">
        {#each BOARDS as b (b.key)}
          <button
            style="--mau:{b.color}"
            class:chon={b.key === mvTarget}
            aria-pressed={b.key === mvTarget}
            data-id="s-o-{BOARD_IDS[b.key]}"
            onclick={() => {
              mvTarget = b.key;
              mvError = '';
            }}
          >{b.label}</button>
        {/each}
      </div>
    </div>
    <div class="hai">
      <div>
        <label class="nhan-o" for="s-ngay">Hạn chót</label>
        <input class="o" id="s-ngay" type="date" data-id="s-ngay" bind:value={mvDate} />
      </div>
      <div>
        <label class="nhan-o" for="s-gio">Giờ</label>
        <input class="o" id="s-gio" type="time" data-id="s-gio" bind:value={mvTime} />
      </div>
    </div>
    {#if needsDue(mvTarget)}
      <p class="goi-y">Ô này bắt buộc có hạn chót. Còn dưới 3 ngày thì việc vào thẳng ô Deadline.</p>
    {/if}
    {#if mvError}<p class="loi" role="alert" data-id="s-loi">{mvError}</p>{/if}
    <div class="ba">
      <button class="nut-phu nut-do" data-id="s-xoa" onclick={() => deleteTask(task)}>Xóa</button>
      <button class="nut-phu" data-id="s-huy" onclick={closeMove}>Hủy</button>
      <button class="nut" data-id="s-luu" onclick={() => saveMove(task)}>Lưu</button>
    </div>
  </BottomSheet>
{:else if sheet?.kind === 'detail'}
  {@const task = sheet.task}
  <BottomSheet id="sheet-chi-tiet-viec" title="Chi tiết việc" onClose={() => (sheet = null)} dirty={() => dtForm() !== formOpened}>
    <div>
      <label class="nhan-o" for="ct-ten">Tên việc</label>
      <input class="o" id="ct-ten" data-id="ct-ten" bind:value={dtTitle} />
    </div>
    <div class="hai">
      <div>
        <label class="nhan-o" for="ct-ngay">Hạn chót</label>
        <input class="o" id="ct-ngay" type="date" data-id="ct-han-ngay" bind:value={dtDate} />
      </div>
      <div>
        <label class="nhan-o" for="ct-gio">Giờ</label>
        <input class="o" id="ct-gio" type="time" data-id="ct-han-gio" bind:value={dtTime} />
      </div>
    </div>
    {#if task.quadrant === 'delegated'}
      <div>
        <label class="nhan-o" for="ct-nho-ai">Nhờ ai</label>
        <input class="o" id="ct-nho-ai" data-id="ct-nho-ai" placeholder="Tên người nhận việc" bind:value={dtDelegate} />
      </div>
    {/if}
    <div>
      <label class="nhan-o" for="ct-link">Địa chỉ / Link</label>
      <div class="nhap">
        <input class="o" id="ct-link" data-id="ct-link" bind:value={dtLink} />
        {#if canOpenHttp(task.link)}
          <button class="nut-phu" data-id="ct-mo-link" onclick={() => openLink(task)}>Mở</button>
        {/if}
      </div>
    </div>
    <div>
      <label class="nhan-o" for="ct-ghi-chu">Ghi chú</label>
      <textarea class="o" id="ct-ghi-chu" rows="3" data-id="ct-ghi-chu" bind:value={dtNote}></textarea>
    </div>
    <div>
      <label class="nhan-o" for="ct-thuong">🎁 Thưởng nếu xong</label>
      <input class="o" id="ct-thuong" data-id="ct-thuong" bind:value={dtReward} />
    </div>
    <div>
      <label class="nhan-o" for="ct-phat">⚡ Phạt nếu trễ</label>
      <input class="o" id="ct-phat" data-id="ct-phat" placeholder="Để trống nếu không phạt" bind:value={dtPenalty} />
    </div>
    {#if dtError}<p class="loi" role="alert">{dtError}</p>{/if}
    <div class="hai">
      <button class="nut-phu nut-do" data-id="ct-xoa" onclick={() => deleteTask(task)}>Xóa</button>
      <button class="nut" data-id="ct-luu" onclick={() => saveDetail(task)}>Lưu</button>
    </div>
  </BottomSheet>
{:else if sheet?.kind === 'penalty'}
  {@const p = sheet.penalty}
  <BottomSheet id="sheet-phat" title="⚡ Hình phạt đã kích hoạt" onClose={() => (sheet = null)}>
    <p class="goi-y">
      {#if p.due_at}
        “{p.source_title}” đã quá hạn lúc <b>{formatDueShort(p.due_at)}</b>.
      {:else}
        {penaltyReason(p)}
      {/if}
    </p>
    <div class="the-dt noi-dung-phat" data-id="sp-noi-dung">{p.text}</div>
    <p class="goi-y">Phạt chỉ kích hoạt 1 lần cho việc này, tới khi bạn làm xong hoặc tự xóa việc.</p>
    <div class="hai">
      <button class="nut-phu" data-id="sp-de-sau" onclick={() => (sheet = null)}>Để sau</button>
      <button class="nut" data-id="sp-da-chiu" onclick={() => servePenalty(p)}>Đã chịu phạt</button>
    </div>
  </BottomSheet>
{/if}

<style>
  .trang-dt {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .phat {
    display: flex;
    gap: 10px;
    align-items: center;
    width: 100%;
    text-align: left;
    background: var(--do-nhat);
    border: var(--day-vien) var(--kieu-vien) var(--do);
    border-radius: calc(12px * var(--ti-bo));
    padding: 9px 12px;
    font-size: calc(13.5px * var(--ti-chu));
    cursor: pointer;
    min-height: 44px;
  }
  .phat .g {
    flex: 1;
  }
  .phat .mui {
    color: var(--do);
    font-size: calc(20px * var(--ti-chu));
    line-height: 1;
  }
  .ma-tran {
    background: var(--mn);
    border: 2px solid var(--m);
    border-radius: calc(20px * var(--ti-bo));
    padding: 6px 6px 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    box-shadow: 4px 4px 0 var(--m);
    margin-bottom: 6px;
    transition:
      background 0.2s,
      border-color 0.2s,
      box-shadow 0.2s;
  }
  .phan-o {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 4px;
  }
  .phan-o button {
    border: 0;
    background: transparent;
    border-radius: calc(14px * var(--ti-bo));
    min-height: 58px;
    padding: 6px 2px;
    font-size: calc(11.5px * var(--ti-chu));
    font-weight: 700;
    color: var(--chu);
    cursor: pointer;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    line-height: 1.15;
    gap: 4px;
    opacity: 0.75;
  }
  .phan-o button i {
    font-style: normal;
    font-size: calc(17px * var(--ti-chu));
    font-weight: 800;
    min-width: 30px;
    height: 26px;
    display: grid;
    place-items: center;
    border-radius: 99px;
    color: var(--mau);
    background: var(--mat);
  }
  .phan-o button.chon {
    background: var(--mau);
    color: #fff;
    opacity: 1;
  }
  .phan-o button.chon i {
    background: rgba(255, 255, 255, 0.25);
    color: #fff;
  }
  .dau-o {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 4px 8px 0;
  }
  .dau-o h2 {
    font-size: calc(20px * var(--ti-chu));
    font-weight: 800;
    letter-spacing: -0.01em;
  }
  .dau-o span {
    font-size: calc(12.5px * var(--ti-chu));
    color: var(--phu);
    font-weight: 600;
  }
  .ds-viec {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 0 4px;
    position: relative;
  }
  .viec {
    display: flex;
    gap: 4px;
    align-items: flex-start;
    background: var(--mat);
    border: var(--day-vien) var(--kieu-vien) var(--vien);
    border-left: 5px solid var(--mau);
    border-radius: calc(14px * var(--ti-bo));
    padding: 4px 4px 4px 2px;
  }
  .hop {
    flex: none;
    width: 44px;
    height: 44px;
    border: 0;
    background: none;
    cursor: pointer;
    display: grid;
    place-items: center;
    padding: 0;
  }
  .hop span {
    width: 24px;
    height: 24px;
    border-radius: calc(7px * var(--ti-bo));
    border: 2px solid var(--vien2);
    background: var(--mat);
  }
  .hop span::after {
    content: '✓';
    display: grid;
    place-items: center;
    height: 100%;
    color: var(--tren-chinh);
    font-weight: 800;
    clip-path: inset(0 100% 0 0);
  }
  .vua-xong .hop span {
    background: var(--chinh);
    border-color: var(--chinh);
  }
  .vua-xong .hop span::after {
    clip-path: inset(0);
    transition: clip-path var(--vua) var(--em);
  }
  .hop-xong {
    flex: none;
    width: 44px;
    height: 44px;
    display: grid;
    place-items: center;
    color: var(--chinh-dam);
    font-weight: 800;
  }
  .noi {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    text-align: left;
    border: 0;
    background: none;
    padding: 8px 0;
    cursor: pointer;
    min-height: 44px;
  }
  .noi.tinh {
    cursor: default;
  }
  .ten {
    font-weight: 600;
    font-size: calc(14.5px * var(--ti-chu));
    line-height: 1.35;
  }
  .viec.xong .ten {
    text-decoration: line-through;
    color: var(--nhat);
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 5px;
    font-size: calc(12px * var(--ti-chu));
    color: var(--phu);
    align-items: center;
  }
  .them {
    flex: none;
    border: 0;
    background: none;
    width: 44px;
    height: 44px;
    border-radius: calc(9px * var(--ti-bo));
    color: var(--phu);
    cursor: pointer;
    font-size: calc(18px * var(--ti-chu));
  }
  .viec {
    user-select: none;
    -webkit-user-select: none;
  }
  .nhac-len {
    outline: 2px solid var(--chu);
    outline-offset: 1px;
  }
  .viec.dang-keo {
    opacity: 0.45;
    border-style: dashed;
  }
  @media (prefers-reduced-motion: no-preference) {
    .viec {
      transition: opacity var(--vua) var(--em);
    }
    .nhac-len {
      animation: rung 0.28s linear;
    }
  }
  @keyframes rung {
    20%,
    60% {
      rotate: -1.5deg;
    }
    40%,
    80% {
      rotate: 1.5deg;
    }
  }
  .xoa-xong {
    flex: none;
    display: grid;
    place-items: center;
    height: 44px;
    padding: 0;
    border: 0;
    background: none;
    cursor: pointer;
  }
  .xoa-xong {
    width: 44px;
    color: var(--nguy-hiem);
  }
  .ba {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr;
    gap: 8px;
  }
  .hoan {
    flex: none;
    align-self: center;
    padding: 0 10px;
    font-size: calc(12.5px * var(--ti-chu));
    margin-right: 4px;
  }
  .nhap-nhanh {
    background: var(--mat2);
  }
  .hang-dau {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 8px;
  }
  .hang-dau span {
    font-size: calc(12px * var(--ti-chu));
    color: var(--phu);
  }
  .nhap {
    display: flex;
    gap: 8px;
    margin-top: 8px;
  }
  .nhap .nut {
    flex: none;
    width: 46px;
    padding: 0;
    font-size: calc(22px * var(--ti-chu));
  }
  .cho-xep {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
  }
  .ma-tran {
    touch-action: pan-y;
  }
  .ma-tran.dang-keo {
    outline: 2px dashed var(--m);
    outline-offset: 3px;
  }
  .ma-tran.tha-vao,
  .phan-o button.tha-vao {
    outline: 3px solid var(--chu);
    outline-offset: 2px;
  }
  .bong-keo {
    position: fixed;
    z-index: 50;
    transform: translate(-50%, -130%);
    pointer-events: none;
    max-width: 70vw;
    padding: 8px 14px;
    border-radius: 99px;
    background: var(--mat);
    border: 2px solid var(--chu);
    box-shadow: 3px 3px 0 var(--chu);
    font-size: calc(13px * var(--ti-chu));
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cho-xep button.dang-keo {
    opacity: 0.4;
  }
  .cho-xep button {
    touch-action: none;
    user-select: none;
    -webkit-user-select: none;
    border: max(1px, var(--day-vien)) dashed var(--vien2);
    background: var(--mat);
    border-radius: 99px;
    padding: 6px 12px;
    font-size: calc(13px * var(--ti-chu));
    font-weight: 600;
    cursor: pointer;
    min-height: 44px;
    text-align: left;
  }
  .da-xong {
    display: flex;
    justify-content: space-between;
    align-items: center;
    width: 100%;
    border: 0;
    background: var(--mat2);
    border-radius: calc(14px * var(--ti-bo));
    padding: 12px 14px;
    min-height: 46px;
    font-weight: 700;
    cursor: pointer;
  }
  .so-xong {
    color: var(--chinh-dam);
  }
  .noi-dung-phat {
    font-size: calc(17px * var(--ti-chu));
    font-weight: 700;
  }
  textarea.o {
    resize: vertical;
  }
</style>
