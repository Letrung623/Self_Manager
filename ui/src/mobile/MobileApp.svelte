<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { api, errorMessage } from '../lib/api';
  import { HEADER_WEEKDAYS } from '../lib/format';
  import { askConfirm, runToastAction, showToast, toastState } from '../lib/uiState.svelte';
  import type { AppStateInfo, Settings, SyncStatus, Timer } from '../lib/types';
  import { slideChosen, toastMove } from '../lib/motion';
  import { areaIcon, themeState } from '../lib/theme.svelte';
  import ConfirmDialog from '../components/ConfirmDialog.svelte';
  import DiaryPage from '../pages/DiaryPage.svelte';
  import NotesPage from '../pages/NotesPage.svelte';
  import GoalsPage from '../pages/GoalsPage.svelte';
  import PomodoroPage from '../pages/PomodoroPage.svelte';
  import RoadmapPage from '../pages/RoadmapPage.svelte';
  import SettingsPage from '../pages/SettingsPage.svelte';
  import BottomSheet from './BottomSheet.svelte';
  import CalendarScreen from './CalendarScreen.svelte';
  import MoreScreen from './MoreScreen.svelte';
  import TodayScreen from './TodayScreen.svelte';
  import { swipeStep } from './moveTask';
  import { TABS, isDiary, swipeRoute, type MobileRoute } from './route';
  import './mobile.css';

  let route = $state<MobileRoute>({ tab: 'hom-nay' });
  const morePage = $derived(route.tab === 'them' ? route.page : undefined);
  let info = $state<AppStateInfo | null>(null);
  let sync = $state<SyncStatus['state']>('unpaired');
  let sessionsToday = $state(0);
  let welcome = $state<{ name: string } | null>(null);
  let scroller = $state<HTMLElement>();
  let diaryRef = $state<DiaryPage>();
  let notesRef = $state<NotesPage>();
  let roadmapRef = $state<RoadmapPage>();

  /** The core closes the diary after 60 s in the background; drafts are stored just before. */
  const DIARY_FLUSH_AFTER_MS = 55_000;
  let bgTimer: ReturnType<typeof setTimeout> | undefined;

  const SYNC_TEXT: Record<SyncStatus['state'], string> = {
    synced: 'đã đồng bộ',
    syncing: 'đang đồng bộ',
    disconnected: 'mất kết nối',
    unpaired: 'chưa ghép máy'
  };

  async function refreshShell() {
    try {
      const [i, s, sy, tm] = await Promise.all([
        api.appState(),
        api.settingsGet(),
        api.syncStatus(),
        api.timerGet()
      ]);
      info = i;
      sync = sy.state;
      sessionsToday = tm.sessions_today;
      if (!s.first_launch_done && !welcome) welcome = { name: s.owner_name ?? '' };
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  async function openFromWidget() {
    try {
      const { target } = await api.noteWidgetTarget();
      if (!target) return;
      await go({ tab: 'ghi-chu' });
      await tick();
      if (target.id) {
        await notesRef?.open(target.id);
        return;
      }
      await notesRef?.add();
      await new Promise((r) => setTimeout(r));
      if (route.tab === 'ghi-chu') await api.noteShowKeyboard();
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  /** env(safe-area-inset-*) only reports the notch and bars with viewport-fit=cover. */
  function coverViewport() {
    const meta = document.querySelector<HTMLMetaElement>('meta[name="viewport"]');
    if (meta && !meta.content.includes('viewport-fit')) meta.content += ', viewport-fit=cover';
  }

  onMount(() => {
    coverViewport();
    refreshShell();
    const unlisteners: (() => void)[] = [];
    const on = (name: string, cb: (p: unknown) => void) =>
      api.onEvent(name, cb).then((u) => unlisteners.push(u));
    on('data_changed', () => refreshShell());
    on('note_open', () => openFromWidget());
    openFromWidget();
    on('day_changed', () => refreshShell());
    on('timer_phase_ended', () => refreshShell());
    on('sync_status_changed', (p) => (sync = (p as { status: SyncStatus }).status.state));

    const onHidden = () => {
      clearTimeout(bgTimer);
      bgTimer = setTimeout(() => diaryRef?.flushAndLock(), DIARY_FLUSH_AFTER_MS);
    };
    const onShown = () => clearTimeout(bgTimer);
    const onVisibility = () => (document.hidden ? onHidden() : onShown());
    window.addEventListener('blur', onHidden);
    window.addEventListener('focus', onShown);
    window.visualViewport?.addEventListener('resize', onViewport);
    window.visualViewport?.addEventListener('scroll', onViewport);
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      unlisteners.forEach((u) => u());
      window.removeEventListener('blur', onHidden);
      window.removeEventListener('focus', onShown);
      window.visualViewport?.removeEventListener('resize', onViewport);
      window.visualViewport?.removeEventListener('scroll', onViewport);
      document.removeEventListener('visibilitychange', onVisibility);
      clearTimeout(bgTimer);
    };
  });

  async function go(target: MobileRoute) {
    const leavingDiary = isDiary(route) && !isDiary(target);
    if (leavingDiary && diaryRef?.hasUnsavedEdit()) {
      askConfirm({
        title: 'Bỏ thay đổi?',
        body: 'Trang nhật ký cũ đang sửa chưa được lưu.',
        confirmLabel: 'Bỏ thay đổi',
        onConfirm: () => {
          diaryRef?.discardEdit();
          return go(target);
        }
      });
      return;
    }
    if (route.tab === 'ghi-chu' && target.tab !== 'ghi-chu' && !((await notesRef?.flush()) ?? true)) {
      askConfirm({
        title: 'Bỏ thay đổi?',
        body: 'Ghi chú đang mở chưa lưu được.',
        confirmLabel: 'Bỏ thay đổi',
        onConfirm: () => {
          notesRef?.discard();
          return go(target);
        }
      });
      return;
    }
    if (leavingDiary) await diaryRef?.flushAndLock();
    const place = (r: MobileRoute) => TABS.findIndex((t) => t.tab === r.tab) + (r.tab === 'them' && r.page ? 0.5 : 0);
    enterFrom = Math.sign(place(target) - place(route));
    route = target;
    if (scroller) scroller.scrollTop = 0;
  }

  let keyboard = $state<{ top: number; bottom: number } | null>(null);
  const aboveKeyboard = $derived(route.tab === 'ghi-chu' ? keyboard : null);

  function onViewport() {
    const v = window.visualViewport;
    if (!v) return;
    const covered = window.innerHeight - v.height;
    keyboard =
      covered > 120 && v.scale === 1 ? { top: v.offsetTop, bottom: covered - v.offsetTop } : null;
  }

  let enterFrom = $state(0);
  let pull = $state(0);
  let swipe: { x: number; y: number; id: number; sideways: boolean } | null = null;
  let swallowClicksUntil = 0;
  const OWN_GESTURE = 'input, textarea, select, [data-own-swipe], .man, .o-bat-len, .lich-cuon, .bang-cuon';

  function onSwipeStart(e: PointerEvent) {
    const own = (e.target as Element).closest(OWN_GESTURE);
    swipe = own || !e.isPrimary ? null : { x: e.clientX, y: e.clientY, id: e.pointerId, sideways: false };
  }

  function onSwipeMove(e: PointerEvent) {
    if (!swipe || e.pointerId !== swipe.id) return;
    const [dx, dy] = [e.clientX - swipe.x, e.clientY - swipe.y];
    if (!swipe.sideways) {
      if (Math.hypot(dx, dy) < 10) return;
      if (Math.abs(dx) < 1.5 * Math.abs(dy)) {
        swipe = null;
        return;
      }
      swipe.sideways = true;
    }
    pull = swipeRoute(route, dx < 0 ? 1 : -1) ? dx : 0;
  }

  function onSwipeEnd(e: PointerEvent) {
    if (!swipe || e.pointerId !== swipe.id) return;
    const step = swipeStep(e.clientX - swipe.x, e.clientY - swipe.y);
    if (swipe.sideways) swallowClicksUntil = performance.now() + 400;
    onSwipeCancel();
    const target = step ? swipeRoute(route, step) : null;
    if (target) go(target);
  }

  function onSwipeCancel() {
    swipe = null;
    pull = 0;
  }

  function onClickCapture(e: MouseEvent) {
    if (performance.now() > swallowClicksUntil) return;
    e.stopPropagation();
    e.preventDefault();
  }

  async function finishWelcome(name: string | null) {
    try {
      await api.settingsUpdate({
        ...(name !== null ? { owner_name: name.trim() || null } : {}),
        first_launch_done: true
      });
      welcome = null;
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  function headerDate(i: AppStateInfo): string {
    const [, m, d] = i.today.split('-');
    return `${HEADER_WEEKDAYS[i.weekday - 1] ?? ''}, ${d}/${m}`;
  }
</script>

<div
  class="dt-app"
  class:co-ban-phim={aboveKeyboard}
  data-id="khung-dien-thoai"
  data-feature="chung"
  style:top={aboveKeyboard && `${aboveKeyboard.top}px`}
  style:bottom={aboveKeyboard && `${aboveKeyboard.bottom}px`}
>
  <header class="dau" data-id="dau-trang" data-feature="chung">
    <img class="logo-dau" src="/logo.png" alt="Self Manager" data-id="logo" />
    <div class="ngay" data-id="ngay-hom-nay">
      {info ? headerDate(info) : ''}
      <small>{info ? `Tuần ${info.iso_week} · ` : ''}<span data-id="trang-thai-dong-bo">{SYNC_TEXT[sync]}</span></small>
    </div>
    <button class="huy-hieu" data-id="chip-dem-pomo" onclick={() => go({ tab: 'pomodoro' })}>⏱ {sessionsToday}/4 phiên</button>
  </header>

  <main
    class="cuon"
    bind:this={scroller}
    onpointerdown={onSwipeStart}
    onpointermove={onSwipeMove}
    onpointerup={onSwipeEnd}
    onpointercancel={onSwipeCancel}
    onclickcapture={onClickCapture}
  >
    {#key `${route.tab}/${morePage ?? ''}`}
    <div
      class="man-truot"
      class:dang-vuot={pull !== 0}
      class:vao={enterFrom !== 0}
      style:--tu={enterFrom}
      style:translate={pull ? `${pull}px 0` : null}
    >
    {#if route.tab === 'hom-nay'}
      <TodayScreen onSwipePastEnd={() => go({ tab: 'pomodoro' })} />
    {:else if route.tab === 'pomodoro'}
      <div class="nhung" data-id="khung-pomodoro">
        <PomodoroPage onTimerUpdated={(tm: Timer) => (sessionsToday = tm.sessions_today)} />
      </div>
    {:else if route.tab === 'lich'}
      <CalendarScreen onNavigateSettings={() => go({ tab: 'them', page: 'cai-dat' })} />
    {:else if route.tab === 'ghi-chu'}
      <div class="nhung" data-id="khung-ghi-chu">
        <NotesPage bind:this={notesRef} />
      </div>
    {:else if !morePage}
      <MoreScreen onOpen={(page) => go({ tab: 'them', page })} />
    {:else}
      <div class="nhung trang-con" data-id="khung-{morePage}">
        <button class="nut-phu ve" data-id="nut-ve-them" onclick={() => go({ tab: 'them' })}>← Thêm</button>
        {#if morePage === 'muc-tieu'}
          <GoalsPage
            onGoalToRoadmap={async (title: string) => {
              await go({ tab: 'them', page: 'lo-trinh' });
              await tick();
              roadmapRef?.openNewWithTitle(title);
            }}
          />
        {:else if morePage === 'lo-trinh'}
          <RoadmapPage bind:this={roadmapRef} onNavigateSettings={() => go({ tab: 'them', page: 'cai-dat' })} />
        {:else if morePage === 'nhat-ky'}
          <DiaryPage bind:this={diaryRef} autoSubmit />
        {:else}
          <SettingsPage onSettingsChanged={(_s: Settings, sy: SyncStatus) => (sync = sy.state)} />
        {/if}
      </div>
    {/if}
    </div>
    {/key}
  </main>

  <nav class="tab" data-id="thanh-tab" data-feature="chung" use:slideChosen={{ key: route.tab, chosen: 'button.chon .bt' }}>
    {#each TABS as t (t.tab)}
      <button
        class:chon={route.tab === t.tab}
        aria-current={route.tab === t.tab ? 'page' : undefined}
        data-id="tab-{t.tab}"
        onclick={() => go({ tab: t.tab } as MobileRoute)}
      >
        <span class="bt"><svg viewBox="0 0 24 24" aria-hidden="true">{@html areaIcon(themeState.look, t.area) ?? t.icon}</svg></span>
        {t.label}
      </button>
    {/each}
  </nav>

  <ConfirmDialog />

  {#if welcome}
    <BottomSheet id="sheet-chao-mung" title="Chào bạn đến với Self Manager" onClose={() => finishWelcome(null)}>
      <p class="goi-y">Mọi dữ liệu đều nằm trên máy của bạn, không cần tài khoản. Bạn muốn được gọi là gì?</p>
      <input class="o" placeholder="Ví dụ: Trung (có thể bỏ qua)" aria-label="Tên của bạn" data-id="o-ten-chao" bind:value={welcome.name} />
      <div class="hai">
        <button class="nut-phu" data-id="nut-bo-qua-chao" onclick={() => finishWelcome(null)}>Bỏ qua</button>
        <button class="nut" data-id="nut-bat-dau" onclick={() => finishWelcome(welcome?.name ?? '')}>Bắt đầu</button>
      </div>
    </BottomSheet>
  {/if}

  {#if toastState.visible}
    <div class="thong-bao" transition:toastMove role="status">
      <span>{toastState.message}</span>
      {#if toastState.action}
        <button data-id="nut-thong-bao" onclick={runToastAction}>{toastState.action.label}</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .dau {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: max(14px, env(safe-area-inset-top)) max(18px, env(safe-area-inset-right)) 10px
      max(18px, env(safe-area-inset-left));
    background: var(--nen);
    border-bottom: var(--day-vien) var(--kieu-vien) var(--vien);
    flex: none;
  }
  .logo-dau {
    width: 34px;
    height: 34px;
    flex: none;
    object-fit: contain;
  }
  .ngay {
    flex: 1;
    font-weight: 800;
    font-size: calc(15px * var(--ti-chu));
    line-height: 1.2;
  }
  .ngay small {
    display: block;
    font-weight: 500;
    font-size: calc(12px * var(--ti-chu));
    color: var(--phu);
  }
  .huy-hieu {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 5px 12px;
    min-height: 44px;
    border-radius: 99px;
    background: var(--nhan-nhat);
    border: var(--day-vien) var(--kieu-vien) var(--nhan);
    font-size: calc(12.5px * var(--ti-chu));
    font-weight: 700;
    color: var(--chu);
    cursor: pointer;
  }
  .cuon {
    flex: 1;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 16px max(16px, env(safe-area-inset-right)) calc(24px + var(--tt-duoi-co, 0px)) max(16px, env(safe-area-inset-left));
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .cuon {
    overflow-x: hidden;
    touch-action: pan-y;
  }
  .man-truot {
    display: flex;
    flex-direction: column;
    gap: 14px;
    transition: translate var(--vua) var(--em);
  }
  .man-truot.dang-vuot {
    transition: none;
  }
  .man-truot.vao {
    animation: truot-vao var(--vua) var(--em);
  }
  @keyframes truot-vao {
    from {
      translate: calc(var(--tu) * 60%) 0;
      opacity: 0.3;
    }
  }
  .trang-con {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .ve {
    align-self: flex-start;
  }
  .tab {
    isolation: isolate;
    flex: none;
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    background: var(--mat);
    border-top: var(--day-vien) var(--kieu-vien) var(--vien);
    padding: 6px max(6px, env(safe-area-inset-right)) max(8px, env(safe-area-inset-bottom))
      max(6px, env(safe-area-inset-left));
  }
  .co-ban-phim .tab {
    display: none;
  }
  .tab button {
    border: 0;
    background: none;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 6px 0;
    min-height: 52px;
    color: var(--phu);
    font-size: calc(11.5px * var(--ti-chu));
    line-height: 1.15;
    text-align: center;
    font-weight: 600;
    border-radius: calc(14px * var(--ti-bo));
  }
  .tab svg {
    width: 22px;
    height: 22px;
    stroke: currentColor;
    fill: none;
    stroke-width: 1.9;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .bt {
    display: grid;
    place-items: center;
    width: 48px;
    height: 28px;
    border-radius: 99px;
    position: relative;
  }
  .tab button.chon .bt::after {
    content: '';
    position: absolute;
    inset: 0;
    z-index: -1;
    border-radius: inherit;
    background: var(--nhan);
  }
  .tab button.chon {
    color: var(--chu);
  }
  .tab button.chon svg {
    stroke: var(--tren-nhan);
  }
  .thong-bao {
    position: fixed;
    left: 16px;
    right: 16px;
    bottom: calc(92px + env(safe-area-inset-bottom));
    z-index: 70;
    background: var(--chu);
    color: var(--tren-chu);
    border-radius: calc(14px * var(--ti-bo));
    padding: 12px 14px;
    font-size: calc(14px * var(--ti-chu));
    font-weight: 600;
    display: flex;
    align-items: center;
    gap: 12px;
    /* Waiting tasks often lie under it, ready for the next drag. */
    pointer-events: none;
  }
  .thong-bao span {
    flex: 1;
  }
  .thong-bao button {
    pointer-events: auto;
    flex: none;
    min-width: 64px;
    min-height: 44px;
    margin: -6px -6px -6px 0;
    padding: 0 12px;
    border: 2px solid currentColor;
    border-radius: calc(10px * var(--ti-bo));
    background: none;
    color: inherit;
    font: inherit;
    font-weight: 800;
    cursor: pointer;
  }
  .dt-app:has(> :global(.them-moi:not(.an))) .thong-bao {
    bottom: calc(168px + env(safe-area-inset-bottom));
  }
</style>
