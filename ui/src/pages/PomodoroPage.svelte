<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from '../lib/api';
  import { formatMmSs } from '../lib/format';
  import { askConfirm, showToast } from '../lib/uiState.svelte';
  import type { Settings, SmallTask, SmallTaskList, Timer, TimerPart } from '../lib/types';
  import { flip } from 'svelte/animate';
  import { fadeOut, rowIn, rowOut } from '../lib/motion';
  import { placeAt } from '../lib/reorder';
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

  let settings = $state<Settings>({
    owner_name: null,
    default_reward_pomodoro: null,
    default_penalty_overdue: null,
    default_penalty_pomodoro: null,
    night_enabled: false,
    prep_minutes: 10,
    work_minutes: 25,
    rest_minutes: 5,
    timer_mode: 'continuous',
    first_launch_done: false,
    remind_events: true,
    remind_events_minutes: 15,
    remind_deadlines: true
  });

  let prepInput = $state('10');
  let workInput = $state('25');
  let restInput = $state('5');

  let prepRadio = $state<HTMLInputElement>();
  let focusRadio = $state<HTMLInputElement>();
  // Opening the page must not animate; only a switch does.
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

  const RING_CIRC = 2 * Math.PI * 120;

  export async function reload() {
    try {
      const [stList, tm, s] = await Promise.all([
        api.smallTaskList(),
        api.timerGet(),
        api.settingsGet()
      ]);
      if (!drag.holdsBack(reload)) list = stList;
      timer = tm;
      settings = s;
      // A change from another device must not overwrite what is being typed.
      if (!document.activeElement?.matches('input')) {
        prepInput = String(s.prep_minutes);
        workInput = String(s.work_minutes);
        restInput = String(s.rest_minutes);
      }
      updateDisplayRemaining();
      onTimerUpdated?.(tm);
    } catch (e) {
      showToast(errorMessage(e));
    }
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

    let unlistenData: (() => void) | null = null;
    let unlistenPhase: (() => void) | null = null;
    api.onEvent('data_changed', () => reload()).then((u) => (unlistenData = u));
    api.onEvent('timer_phase_ended', () => reload()).then((u) => (unlistenPhase = u));
    let unlistenDay: (() => void) | null = null;
    api.onEvent('day_changed', () => reload()).then((u) => (unlistenDay = u));

    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') optOpen = false;
    };
    window.addEventListener('keydown', onKey);
    return () => {
      clearInterval(interval);
      unlistenData?.();
      unlistenPhase?.();
      unlistenDay?.();
      window.removeEventListener('keydown', onKey);
    };
  });

  async function saveDuration(kind: 'prep' | 'work' | 'rest') {
    const raw = kind === 'prep' ? prepInput : kind === 'work' ? workInput : restInput;
    const val = Number(raw);
    const patch =
      kind === 'prep'
        ? { prep_minutes: val }
        : kind === 'work'
          ? { work_minutes: val }
          : { rest_minutes: val };
    try {
      const updated = await api.settingsUpdate(patch);
      settings = updated;
      await reload();
    } catch (e) {
      showToast(errorMessage(e));
      prepInput = String(settings.prep_minutes);
      workInput = String(settings.work_minutes);
      restInput = String(settings.rest_minutes);
    }
  }

  async function setMode(mode: 'continuous' | 'stepwise') {
    try {
      settings = await api.settingsUpdate({ timer_mode: mode });
      await reload();
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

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

  async function selectPart(next: TimerPart) {
    try {
      timer = await api.timerSelect(next);
      switched = true;
      updateDisplayRemaining();
      onTimerUpdated?.(timer);
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function startTimer() {
    try {
      timer = await api.timerStart();
      updateDisplayRemaining();
      onTimerUpdated?.(timer);
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function pauseTimer() {
    try {
      timer = await api.timerPause();
      updateDisplayRemaining();
      onTimerUpdated?.(timer);
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function resetPhase() {
    try {
      timer = await api.timerResetPhase();
      updateDisplayRemaining();
      onTimerUpdated?.(timer);
      showToast('Đã quay lại đầu phiên');
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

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

  async function toggleDone(st: SmallTask) {
    try {
      const nextDone = !st.done;
      list = await api.smallTaskSetDone(st.id, nextDone);
      if (nextDone && st.reward) {
        showToast(`🎁 Thưởng: ${st.reward}`);
      }
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function undoTick() {
    try {
      list = await api.smallTaskUndoLastTick();
      showToast('Đã hoàn tác lần tick gần nhất');
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function moveRow(idx: number, dir: -1 | 1) {
    const targetIdx = idx + dir;
    if (targetIdx < 0 || targetIdx >= list.items.length) return;
    const item = list.items[idx];
    const remaining = list.items.filter((x) => x.id !== item.id);
    const afterId = targetIdx === 0 ? null : remaining[targetIdx - 1].id;
    try {
      list = await api.smallTaskReorder(item.id, afterId);
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function onDrop(item: SmallTask, at: Spot) {
    const afterId = placeAt(list.items.map((x) => x.id), item.id, at.slot);
    if (afterId === undefined) return;
    try {
      list = await api.smallTaskReorder(item.id, afterId);
    } catch (e) {
      showToast(errorMessage(e));
    }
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
    if (!optTask) return;
    try {
      list = await api.smallTaskUpdate(optTask.id, {
        title: optTitle,
        repeats_daily: optRepeats,
        reward: optReward || null,
        penalty: optPenalty || null
      });
      optOpen = false;
    } catch (e) {
      showToast(errorMessage(e));
    }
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
  const totalForRing = $derived.by(() => {
    if (timer.status === 'idle') return settings.work_minutes * 60_000;
    return Math.max(1, timer.phase_total_ms);
  });
  const dashOffset = $derived(RING_CIRC * (1 - Math.min(1, displayRemainingMs / totalForRing)));
  const allDoneToday = $derived(list.total > 0 && list.done === list.total);
</script>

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
                <div>
                  <span class="nhan-o">Chuẩn bị</span>
                  <div class="phien-so">
                    <input
                      data-id="tl-chuan-bi"
                      aria-label="Số phút chuẩn bị"
                      bind:value={prepInput}
                      onblur={() => saveDuration('prep')}
                      onkeydown={(e) => { if (e.key === 'Enter') saveDuration('prep'); }}
                    />
                    <span class="nho">phút</span>
                  </div>
                </div>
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
                <div>
                  <span class="nhan-o">Làm</span>
                  <div class="phien-so">
                    <input
                      data-id="tl-lam"
                      aria-label="Số phút làm"
                      bind:value={workInput}
                      onblur={() => saveDuration('work')}
                      onkeydown={(e) => { if (e.key === 'Enter') saveDuration('work'); }}
                    />
                    <span class="nho">phút</span>
                  </div>
                </div>
                <div>
                  <span class="nhan-o">Nghỉ</span>
                  <div class="phien-so">
                    <input
                      data-id="tl-nghi"
                      aria-label="Số phút nghỉ"
                      bind:value={restInput}
                      onblur={() => saveDuration('rest')}
                      onkeydown={(e) => { if (e.key === 'Enter') saveDuration('rest'); }}
                    />
                    <span class="nho">phút</span>
                  </div>
                </div>
              </div>
            </div>
          </div>

          <div class="hang hang-che-do">
            {#if part === 'focus'}
              <div class="chon-che-do" data-id="chon-che-do" data-feature="pomodoro">
                <label>
                  <input
                    type="radio"
                    name="che-do"
                    checked={settings.timer_mode === 'continuous'}
                    data-id="che-do-lien-mach"
                    onchange={() => setMode('continuous')}
                  />
                  <span>Liền mạch</span>
                </label>
                <label>
                  <input
                    type="radio"
                    name="che-do"
                    checked={settings.timer_mode === 'stepwise'}
                    data-id="che-do-ngat-quang"
                    onchange={() => setMode('stepwise')}
                  />
                  <span>Ngắt quãng</span>
                </label>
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
            <button class="nut-icon" onclick={() => moveRow(idx, -1)} disabled={idx === 0}>↑</button>
            <button class="nut-icon" onclick={() => moveRow(idx, 1)} disabled={idx === list.items.length - 1}>↓</button>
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
  <div class="o-bat-len" out:fadeOut data-id="o-viec-nho">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-viec-nho-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-viec-nho-tieu-de">Tùy chọn việc nhỏ</h2>
        <button class="nut-icon" data-id="o-viec-nho-dong" onclick={() => (optOpen = false)}>✕</button>
      </div>
      <div class="o-bat-len-noi">
        <div class="nhom-o">
          <label class="nhan-o" for="vn-tuy-chon-ten">Tên việc</label>
          <input id="vn-tuy-chon-ten" class="o-dien" data-id="vn-tuy-chon-ten" bind:value={optTitle} />
        </div>
        <div class="dong-cai-dat" data-id="vn-tuy-chon-lap">
          <div class="gian">
            <b>🔁 Lặp lại hằng ngày</b>
            <p class="nho">Tự xuất hiện lại mỗi ngày, khỏi gõ lại.</p>
          </div>
          <input type="checkbox" class="cong-tac" data-id="vn-cong-tac-lap" bind:checked={optRepeats} />
        </div>
        <div class="luoi luoi-2">
          <div class="nhom-o">
            <label class="nhan-o" for="vn-thuong">🎁 Thưởng</label>
            <input id="vn-thuong" class="o-dien" data-id="vn-thuong" placeholder="Để trống" bind:value={optReward} />
          </div>
          <div class="nhom-o">
            <label class="nhan-o" for="vn-phat">⚡ Phạt</label>
            <input id="vn-phat" class="o-dien" data-id="vn-phat" placeholder="Để trống" bind:value={optPenalty} />
          </div>
        </div>
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu nut-nguy" style="margin-right:auto" data-id="vn-xoa" onclick={deleteOptions}>Xóa</button>
        <button class="nut" data-id="vn-luu" onclick={saveOptions}>Lưu</button>
      </div>
    </div>
  </div>
{/if}
