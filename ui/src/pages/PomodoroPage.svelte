<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage, onEvents } from '../lib/api';
  import Dialog from '../components/Dialog.svelte';
  import TextField from '../lib/TextField.svelte';
  import { formatMmSs } from '../lib/format';
  import { askConfirm, orToast, showToast } from '../lib/uiState.svelte';
  import { SETTINGS_BEFORE_LOAD } from '../lib/types';
  import type { Settings, SmallTask, SmallTaskList, Timer, TimerPart } from '../lib/types';
  import { flip } from 'svelte/animate';
  import { rowIn, rowOut } from '../lib/motion';
  import { placeAt, placeStep } from '../lib/reorder';
  import { RowDrag, type Spot } from '../lib/rowDrag.svelte';
  import DragCard from '../components/DragCard.svelte';

  let {
    onTimerUpdated
  }: {
    onTimerUpdated?: (timer: Timer) => void;
  } = $props();

  let list = $state<SmallTaskList>({
    date: '',
    items: [],
    total: 0,
    done: 0,
    current_id: null,
    can_undo: false,
    reward_text: null
  });

  let timer = $state<Timer>({
    status: 'idle',
    phase: null,
    mode: 'continuous',
    cycle: 1,
    phase_total_ms: 0,
    remaining_ms: 25 * 60_000,
    phase_ends_at: null,
    sessions_today: 0,
    focus_minutes_today: 0,
    alarm_ready: true
  });

  let settings = $state<Settings>(SETTINGS_BEFORE_LOAD);

  type Phase = NonNullable<Timer['phase']>;
  let minutes = $state<Record<Phase, string>>({ prep: '10', work: '25', rest: '5' });

  let prepRadio = $state<HTMLInputElement>();
  let focusRadio = $state<HTMLInputElement>();
  let switched = $state(false);

  let newSmallTitle = $state('');
  let displayRemainingMs = $state(25 * 60_000);
  const drag = new RowDrag<SmallTask>({ drop: onDrop });
  const rows = $derived(drag.rows('small', list.items));

  let optOpen = $state(false);
  let optTask = $state<SmallTask | null>(null);
  let optTitle = $state('');
  let optRepeats = $state(false);
  let optReward = $state('');
  let optPenalty = $state('');

  const MODES = [
    { mode: 'continuous', dataId: 'che-do-lien-mach', label: 'Liền mạch' },
    { mode: 'stepwise', dataId: 'che-do-ngat-quang', label: 'Ngắt quãng' }
  ] as const;
  const RING_CIRC = 2 * Math.PI * 120;

  export async function reload() {
    await orToast(async () => {
      const [stList, tm, s] = await Promise.all([
        api.smallTaskList(),
        api.timerGet(),
        api.settingsGet()
      ]);
      if (!drag.holdsBack(reload)) list = stList;
      settings = s;
      if (!document.activeElement?.matches('input')) showSavedDurations();
      showTimer(tm);
    });
  }

  function showTimer(tm: Timer) {
    timer = tm;
    updateDisplayRemaining();
    onTimerUpdated?.(tm);
  }

  function updateDisplayRemaining() {
    if (timer.status === 'running' && timer.phase_ends_at !== null) {
      displayRemainingMs = Math.max(0, timer.phase_ends_at - Date.now());
    } else if (timer.status === 'idle') {
      displayRemainingMs = settings.work_minutes * 60_000;
    } else {
      displayRemainingMs = timer.remaining_ms;
    }
  }

  onMount(() => {
    reload();
    const interval = setInterval(async () => {
      updateDisplayRemaining();
      if (timer.status === 'running' && timer.phase_ends_at !== null && Date.now() >= timer.phase_ends_at) {
        await reload();
      }
    }, 250);

    const unlisten = onEvents({ data_changed: reload, timer_phase_ended: reload, day_changed: reload });
    return () => {
      clearInterval(interval);
      unlisten();
    };
  });

  function showSavedDurations() {
    minutes = {
      prep: String(settings.prep_minutes),
      work: String(settings.work_minutes),
      rest: String(settings.rest_minutes)
    };
  }

  async function saveDuration(phase: Phase) {
    if (!minutes[phase].trim()) return showSavedDurations();
    try {
      settings = await api.settingsUpdate({ [`${phase}_minutes`]: Number(minutes[phase]) });
      await reload();
    } catch (e) {
      showToast(errorMessage(e));
      showSavedDurations();
    }
  }

  const setMode = (mode: Settings['timer_mode']) =>
    orToast(async () => {
      settings = await api.settingsUpdate({ timer_mode: mode });
      await reload();
    });

  function pickPart(next: TimerPart) {
    // The browser has already moved the dot; keep it on the real part until the core has switched.
    const shown = part === 'prep' ? prepRadio : focusRadio;
    if (shown) shown.checked = true;
    const atStart =
      notStarted ||
      (timer.status !== 'running' &&
        timer.remaining_ms === timer.phase_total_ms &&
        timer.cycle === 1 &&
        timer.phase !== 'rest');
    if (atStart) {
      selectPart(next);
      return;
    }
    askConfirm({
      title: 'Bỏ phần đang chạy?',
      body: 'Phần đang chạy dở sẽ bị bỏ và không được tính. Các phiên đã xong vẫn giữ nguyên.',
      confirmLabel: 'Bỏ và chuyển',
      danger: false,
      onConfirm: () => selectPart(next)
    });
  }

  const selectPart = (next: TimerPart) =>
    orToast(async () => {
      const tm = await api.timerSelect(next);
      switched = true;
      showTimer(tm);
    });

  const startTimer = () => orToast(async () => showTimer(await api.timerStart()));

  const pauseTimer = () => orToast(async () => showTimer(await api.timerPause()));

  const resetPhase = () =>
    orToast(async () => {
      showTimer(await api.timerResetPhase());
      showToast('Đã quay lại đầu phiên');
    });

  async function addSmallTask() {
    const trimmed = newSmallTitle.trim();
    if (!trimmed) return;
    newSmallTitle = '';
    try {
      list = await api.smallTaskCreate(trimmed);
    } catch (e) {
      newSmallTitle ||= trimmed;
      showToast(errorMessage(e));
    }
  }

  const toggleDone = (st: SmallTask) =>
    orToast(async () => {
      const nextDone = !st.done;
      list = await api.smallTaskSetDone(st.id, nextDone);
      if (nextDone && st.reward) showToast(`🎁 Thưởng: ${st.reward}`);
    });

  const undoTick = () =>
    orToast(async () => {
      list = await api.smallTaskUndoLastTick();
      showToast('Đã hoàn tác lần tick gần nhất');
    });

  const ids = () => list.items.map((x) => x.id);

  async function putAfter(id: string, afterId: string | null | undefined) {
    if (afterId === undefined) return;
    await orToast(async () => (list = await api.smallTaskReorder(id, afterId)));
  }

  const moveRow = (id: string, dir: -1 | 1) => putAfter(id, placeStep(ids(), id, dir));

  function onDrop(item: SmallTask, at: Spot) {
    return putAfter(item.id, placeAt(ids(), item.id, at.slot));
  }

  function openOptions(st: SmallTask) {
    optTask = st;
    optTitle = st.title;
    optRepeats = st.repeats_daily;
    optReward = st.reward ?? '';
    optPenalty = st.penalty ?? '';
    optOpen = true;
  }

  async function saveOptions() {
    const id = optTask?.id;
    if (!id) return;
    await orToast(async () => {
      list = await api.smallTaskUpdate(id, {
        title: optTitle,
        repeats_daily: optRepeats,
        reward: optReward || null,
        penalty: optPenalty || null
      });
      optOpen = false;
    });
  }

  function deleteOptions() {
    if (!optTask) return;
    const target = optTask;
    askConfirm({
      title: 'Xóa việc nhỏ',
      body: `Bạn chắc chắn muốn xóa “${target.title}”?`,
      onConfirm: async () => {
        list = await api.smallTaskDelete(target.id);
        optOpen = false;
        showToast('Đã xóa việc nhỏ');
      }
    });
  }

  const currentTask = $derived(list.items.find((i) => i.id === list.current_id) ?? null);
  const part = $derived<TimerPart>(timer.phase === 'prep' ? 'prep' : 'focus');
  const notStarted = $derived(timer.status === 'idle' || (timer.status === 'waiting' && timer.phase === 'prep'));
  const phaseChipLabel = $derived.by(() => {
    if (timer.phase === 'prep') return 'Chuẩn bị';
    if (timer.phase === 'rest') return 'Nghỉ';
    return `Làm · phiên ${timer.cycle}/4`;
  });
  const totalForRing = $derived(
    timer.status === 'idle' ? settings.work_minutes * 60_000 : Math.max(1, timer.phase_total_ms)
  );
  const dashOffset = $derived(RING_CIRC * (1 - Math.min(1, displayRemainingMs / totalForRing)));
  const allDoneToday = $derived(list.total > 0 && list.done === list.total);
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (optOpen = false)} />

{#snippet minutesField(phase: Phase, dataId: string, label: string)}
  <div>
    <span class="nhan-o">{label}</span>
    <div class="phien-so">
      <input
        data-id={dataId}
        aria-label="Số phút {label.toLowerCase()}"
        bind:value={minutes[phase]}
        onblur={() => saveDuration(phase)}
        onkeydown={(e) => { if (e.key === 'Enter') saveDuration(phase); }}
      />
      <span class="nho">phút</span>
    </div>
  </div>
{/snippet}

<section data-page data-id="trang-pomodoro" data-feature="pomodoro" use:drag.root>
  <div class="trang">
    <div class="tieu-de-trang" data-id="pomo-tieu-de" data-feature="pomodoro">
      <div>
        <h1>Pomodoro</h1>
        <p class="mo-ta">{settings.work_minutes} phút làm · {settings.rest_minutes} phút nghỉ, 4 phiên. Cần chia nhỏ việc trước thì chọn “Chuẩn bị”.</p>
      </div>
    </div>

    {#if list.reward_text}
      <div class="dai dai-thuong" data-id="dai-phan-thuong" data-feature="pomodoro cai-dat">
        <span class="bieu">🎁</span>
        {#if allDoneToday}
          <div class="gian">Đã xong hết hôm nay, nhận thưởng: <b>{list.reward_text}</b></div>
        {:else}
          <div class="gian">Xong hết hôm nay để nhận: <b>{list.reward_text}</b></div>
        {/if}
        <span class="chip" style="background:var(--be-mat)">{list.done}/{list.total} việc</span>
      </div>
    {/if}

    <section class="the" data-id="khu-dong-ho" data-feature="pomodoro">
      <div class="pomo-dong-ho" class:da-doi={switched}>
        <div class="vong-dong-ho" data-id="dong-ho-tron" data-feature="pomodoro">
          <svg viewBox="0 0 280 280">
            <circle class="vong-nen" cx="140" cy="140" r="120" />
            <circle
              class="vong-chay"
              cx="140"
              cy="140"
              r="120"
              stroke-dasharray={RING_CIRC.toFixed(1)}
              stroke-dashoffset={dashOffset.toFixed(1)}
            />
          </svg>
          {#key part}
            <div class="vong-giua">
              <span class="phien-chip">{phaseChipLabel}</span>
              <span class="so-lon">{formatMmSs(displayRemainingMs)}</span>
              <span class="nho" style="margin-top:6px">
                {timer.status === 'paused' ? 'đang tạm dừng' : timer.status === 'waiting' ? 'chờ bấm Chạy' : 'còn lại'}
              </span>
            </div>
          {/key}
        </div>

        <div style="display:flex;flex-direction:column;gap:16px;min-width:0">
          <div data-id="viec-dang-lam" data-feature="pomodoro">
            <span class="nho">Đang làm</span>
            <h2 style="font-size:calc(22px * var(--ti-chu))">{currentTask ? currentTask.title : 'Chưa có việc nào'}</h2>
          </div>

          <div data-id="chinh-thoi-luong" data-feature="pomodoro">
            <div
              class="cac-phien"
              class:chon-chuan-bi={part === 'prep'}
              role="radiogroup"
              aria-label="Chọn đồng hồ"
              data-id="chon-phan"
            >
              <div class="phien">
                <label class="phien-chon">
                  <input
                    type="radio"
                    name="phan"
                    data-id="phan-chuan-bi"
                    aria-label="Chuẩn bị"
                    checked={part === 'prep'}
                    bind:this={prepRadio}
                    onchange={() => pickPart('prep')}
                  />
                </label>
                {@render minutesField('prep', 'tl-chuan-bi', 'Chuẩn bị')}
              </div>
              <div class="phien phien-doi">
                <label class="phien-chon">
                  <input
                    type="radio"
                    name="phan"
                    data-id="phan-lam-nghi"
                    aria-label="Làm + Nghỉ"
                    checked={part === 'focus'}
                    bind:this={focusRadio}
                    onchange={() => pickPart('focus')}
                  />
                </label>
                {@render minutesField('work', 'tl-lam', 'Làm')}
                {@render minutesField('rest', 'tl-nghi', 'Nghỉ')}
              </div>
            </div>
          </div>

          <div class="hang hang-che-do">
            {#if part === 'focus'}
              <div class="chon-che-do" data-id="chon-che-do" data-feature="pomodoro">
                {#each MODES as { mode, dataId, label } (mode)}
                  <label>
                    <input
                      type="radio"
                      name="che-do"
                      checked={settings.timer_mode === mode}
                      data-id={dataId}
                      onchange={() => setMode(mode)}
                    />
                    <span>{label}</span>
                  </label>
                {/each}
              </div>
              <span class="nho">
                {settings.timer_mode === 'continuous'
                  ? 'Tự chạy 4 phiên theo thứ tự danh sách, tự đổ chuông.'
                  : 'Hết mỗi vòng thì dừng, chọn việc tiếp rồi bấm Chạy.'}
              </span>
            {:else}
              <span class="nho">Hết giờ thì đổ chuông rồi dừng. Bấm Chạy để vào phiên làm.</span>
            {/if}
          </div>

          <div class="hang">
            <button
              class="nut-phu"
              data-id="nut-quay-lai"
              disabled={notStarted}
              onclick={resetPhase}
            >↺ Quay lại</button>
            <button
              class="nut"
              data-id="nut-chay"
              disabled={timer.status === 'running'}
              onclick={startTimer}
            >▶ Chạy</button>
            <button
              class="nut-phu"
              data-id="nut-tam-dung"
              disabled={timer.status !== 'running'}
              onclick={pauseTimer}
            >⏸ Tạm dừng</button>
          </div>

          <div class="bo-dem" data-id="bo-dem-phien" data-feature="pomodoro">
            <div class="cac-cham">
              {#each [1, 2, 3, 4] as idx}
                <span class:xong={timer.sessions_today >= idx}></span>
              {/each}
            </div>
            <span><b>Hôm nay: {timer.sessions_today}/4 phiên</b> · {timer.focus_minutes_today} phút tập trung</span>
          </div>
        </div>
      </div>
    </section>

    <section class="the" data-id="danh-sach-viec-nho" data-feature="pomodoro" data-drop="small">
      <div class="the-tieu-de">
        <h2>Việc nhỏ hôm nay</h2>
        <button
          class="nut-phu"
          data-id="nut-undo"
          disabled={!list.can_undo}
          onclick={undoTick}
        >↶ Undo</button>
      </div>
      <div class="hang" style="flex-wrap:nowrap;margin-bottom:8px">
        <input
          class="o-dien"
          placeholder="Gõ việc nhỏ rồi Enter, ví dụ: Viết mục 3.3"
          data-id="o-them-viec-nho"
          bind:value={newSmallTitle}
          onkeydown={(e) => { if (e.key === 'Enter') addSmallTask(); }}
        />
        <button class="nut" data-id="nut-them-viec-nho" onclick={addSmallTask}>Thêm</button>
      </div>
      <p class="nho an-dt" style="margin-bottom:4px">Kéo ⋮⋮ để sắp thứ tự. Chế độ Liền mạch chạy từ trên xuống.</p>

      <div class="cac-dong" data-rows>
      {#each rows as st, idx (st.id)}
        <div
          class="dong-viec-nho"
          class:da-xong={st.done}
          class:dang-lam={st.id === list.current_id}
          role="group"
          class:dang-keo={drag.lifted(st.id)}
          data-id={st.id}
          data-row={st.id}
          use:drag.row={{ item: st, from: 'small' }}
          animate:flip={{ duration: drag.slideMs(rows.length) }}
          in:rowIn={list.items.length}
          out:rowOut={list.items.length}
        >
          <span class="tay-nam">⋮⋮</span>
          <span class="so-thu-tu">{idx + 1}</span>
          <input
            type="checkbox"
            class="o-tick"
            checked={st.done}
            onchange={() => toggleDone(st)}
          />
          <span class="ten"><span class="gach-xong">{st.title}</span></span>
          {#if st.id === list.current_id}
            <span class="chip chip-xanh">▶ đang làm</span>
          {/if}
          {#if st.repeats_daily}
            <span class="chip" title="Lặp lại hằng ngày">🔁 hằng ngày</span>
          {/if}
          {#if st.reward}
            <span title="Có thưởng">🎁</span>
          {/if}
          {#if st.penalty}
            <span title="Có phạt">⚡</span>
          {/if}
          <span class="len-xuong">
            <button class="nut-icon" onclick={() => moveRow(st.id, -1)} disabled={idx === 0}>↑</button>
            <button class="nut-icon" onclick={() => moveRow(st.id, 1)} disabled={idx === list.items.length - 1}>↓</button>
          </span>
          <button class="nut-icon" onclick={() => openOptions(st)}>…</button>
        </div>
      {/each}
      </div>

      {#if list.items.length === 0}
        <p class="nho o-rong" style="padding:12px 0">Chưa có việc nhỏ nào hôm nay. Hãy thêm việc đầu tiên ở trên.</p>
      {/if}
    </section>
  </div>
</section>

<DragCard {drag} />

{#if optOpen && optTask}
  <Dialog id="o-viec-nho" title="Tùy chọn việc nhỏ" closeId="o-viec-nho-dong" onClose={() => (optOpen = false)}>
    <TextField id="vn-tuy-chon-ten" label="Tên việc" bind:value={optTitle} />
    <div class="dong-cai-dat" data-id="vn-tuy-chon-lap">
      <div class="gian">
        <b>🔁 Lặp lại hằng ngày</b>
        <p class="nho">Tự xuất hiện lại mỗi ngày, khỏi gõ lại.</p>
      </div>
      <input type="checkbox" class="cong-tac" data-id="vn-cong-tac-lap" bind:checked={optRepeats} />
    </div>
    <div class="luoi luoi-2">
      <TextField id="vn-thuong" label="🎁 Thưởng" placeholder="Để trống" bind:value={optReward} />
      <TextField id="vn-phat" label="⚡ Phạt" placeholder="Để trống" bind:value={optPenalty} />
    </div>
    {#snippet footer()}
      <button class="nut-phu nut-nguy" style="margin-right:auto" data-id="vn-xoa" onclick={deleteOptions}>Xóa</button>
      <button class="nut" data-id="vn-luu" onclick={saveOptions}>Lưu</button>
    {/snippet}
  </Dialog>
{/if}
