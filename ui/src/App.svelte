<script lang="ts">
  import { onMount } from 'svelte';
  import { api, errorMessage } from './lib/api';
  import { formatHeaderDate } from './lib/format';
  import { askConfirm, confirmState, toastState, showToast } from './lib/uiState.svelte';
  import { aiDialogState, parseAiDialogRequest } from './lib/aiDialog.svelte';
  import { offerLostData } from './lib/dataCopies';
  import { aiLinkedText, aiToolLabel, aiToolToasts } from './lib/aiTools';
  import type { McpActivity } from './lib/api';
  import type { AppStateInfo, Settings, SyncStatus, Timer } from './lib/types';
  import { fadeOut, slideChosen, toastMove } from './lib/motion';

  import AreaIcon from './components/AreaIcon.svelte';
  import UpdateNotice from './components/UpdateNotice.svelte';
  import ConfirmDialog from './components/ConfirmDialog.svelte';
  import MissingNoteFiles from './components/MissingNoteFiles.svelte';
  import ActuallyOutputPage from './pages/ActuallyOutputPage.svelte';
  import PomodoroPage from './pages/PomodoroPage.svelte';
  import TimetablePage from './pages/TimetablePage.svelte';
  import RoadmapPage from './pages/RoadmapPage.svelte';
  import GoalsPage from './pages/GoalsPage.svelte';
  import DiaryPage from './pages/DiaryPage.svelte';
  import NotesPage from './pages/NotesPage.svelte';
  import SettingsPage from './pages/SettingsPage.svelte';

  type PageKey =
    | 'actually-output'
    | 'pomodoro'
    | 'thoi-khoa-bieu'
    | 'lo-trinh'
    | 'muc-tieu'
    | 'nhat-ky'
    | 'ghi-chu'
    | 'cai-dat';

  let currentPage = $state<PageKey>('actually-output');
  let mobileMenuOpen = $state(false);

  let appInfo = $state<AppStateInfo>({
    today: '2026-12-16',
    weekday: 3,
    iso_week: 51,
    platform: 'windows'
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
    first_launch_done: true,
    remind_events: true,
    remind_events_minutes: 15,
    remind_deadlines: true
  });
  let sync = $state<SyncStatus>({
    state: 'unpaired',
    this_device_name: 'Windows',
    devices: [],
    problem: 'none',
    problem_device_id: null
  });
  let sessionsToday = $state(0);

  let welcomeOpen = $state(false);
  /** Holds the welcome back: it would hide that an owner's data is missing. */
  let lookingForLostData = true;
  let timerRunning = $state(true);
  let welcomeName = $state('');

  let diaryRef = $state<DiaryPage | undefined>(undefined);
  let notesRef = $state<NotesPage | undefined>(undefined);
  let roadmapRef = $state<RoadmapPage | undefined>(undefined);

  /** The core closes the diary after 60 s without focus; drafts are stored just before. */
  const DIARY_FLUSH_AFTER_MS = 55_000;
  let bgTimer: ReturnType<typeof setTimeout> | undefined;

  async function refreshShell() {
    try {
      const [info, s, sy, tm] = await Promise.all([
        api.appState(),
        api.settingsGet(),
        api.syncStatus(),
        api.timerGet()
      ]);
      appInfo = info;
      settings = s;
      sync = sy;
      sessionsToday = tm.sessions_today;
      timerRunning = tm.status === 'running';
      if (!s.first_launch_done && !welcomeOpen && !lookingForLostData) {
        welcomeName = s.owner_name ?? '';
        welcomeOpen = true;
      }
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  onMount(() => {
    const welcomeNext = () => {
      lookingForLostData = false;
      return refreshShell();
    };
    offerLostData(welcomeNext).then((asked) => (asked ? refreshShell() : welcomeNext()), welcomeNext);
    let unlistenData: (() => void) | null = null;
    let unlistenDay: (() => void) | null = null;
    let unlistenPhase: (() => void) | null = null;
    let unlistenSync: (() => void) | null = null;
    let unlistenAiDialog: (() => void) | null = null;
    let unlistenAiActivity: (() => void) | null = null;
    let unlistenAiLinked: (() => void) | null = null;
    api.onEvent('data_changed', () => refreshShell()).then((u) => (unlistenData = u));
    api.onEvent('day_changed', () => refreshShell()).then((u) => (unlistenDay = u));
    api.onEvent('timer_phase_ended', () => refreshShell()).then((u) => (unlistenPhase = u));

    api
      .onEvent('ai_dialog_request', (p) => {
        const req = parseAiDialogRequest(p);
        if (!req || confirmState.open || welcomeOpen) return;
        aiDialogState.pending = req;
        navigateTo(req.dialog === 'timetable_import' ? 'thoi-khoa-bieu' : 'cai-dat');
      })
      .then((u) => (unlistenAiDialog = u));

    api
      .onEvent('ai_activity', (p) => {
        const a = p as McpActivity;
        if (a.ok && aiToolToasts(a.tool)) showToast(`🤖 ${a.client} ${aiToolLabel(a.tool)}`);
      })
      .then((u) => (unlistenAiActivity = u));

    api
      .onEvent('ai_app_linked', (p) => {
        showToast(aiLinkedText(p as { linked: string[]; restart: string[] }), 6000);
      })
      .then((u) => (unlistenAiLinked = u));

    api
      .onEvent('sync_status_changed', (p) => (sync = (p as { status: SyncStatus }).status))
      .then((u) => (unlistenSync = u));

    const onBlur = () => {
      clearTimeout(bgTimer);
      bgTimer = setTimeout(() => diaryRef?.flushAndLock(), DIARY_FLUSH_AFTER_MS);
    };
    const onFocus = () => clearTimeout(bgTimer);
    window.addEventListener('blur', onBlur);
    window.addEventListener('focus', onFocus);
    return () => {
      unlistenData?.();
      unlistenDay?.();
      unlistenPhase?.();
      unlistenSync?.();
      unlistenAiDialog?.();
      unlistenAiActivity?.();
      unlistenAiLinked?.();
      window.removeEventListener('blur', onBlur);
      window.removeEventListener('focus', onFocus);
      clearTimeout(bgTimer);
    };
  });

  async function navigateTo(target: PageKey) {
    if (currentPage === 'nhat-ky' && target !== 'nhat-ky' && diaryRef?.hasUnsavedEdit()) {
      askConfirm({
        title: 'Bỏ thay đổi?',
        body: 'Trang nhật ký cũ đang sửa chưa được lưu.',
        confirmLabel: 'Bỏ thay đổi',
        onConfirm: () => {
          diaryRef?.discardEdit();
          return navigateTo(target);
        }
      });
      return;
    }
    if (currentPage === 'ghi-chu' && target !== 'ghi-chu' && !((await notesRef?.flush()) ?? true)) {
      askConfirm({
        title: 'Bỏ thay đổi?',
        body: 'Ghi chú đang mở chưa lưu được.',
        confirmLabel: 'Bỏ thay đổi',
        onConfirm: () => {
          notesRef?.discard();
          return navigateTo(target);
        }
      });
      return;
    }
    if (currentPage === 'nhat-ky' && target !== 'nhat-ky') {
      await diaryRef?.flushAndLock();
    }
    currentPage = target;
    mobileMenuOpen = false;
    window.scrollTo(0, 0);
  }

  async function finishWelcome(saveName: boolean) {
    try {
      settings = await api.settingsUpdate({
        ...(saveName ? { owner_name: welcomeName.trim() || null } : {}),
        first_launch_done: true
      });
      welcomeOpen = false;
    } catch (e) {
      showToast(errorMessage(e));
    }
  }

  function syncText(): string {
    switch (sync.state) {
      case 'synced':
        return 'Đã đồng bộ';
      case 'syncing':
        return 'Đang đồng bộ';
      case 'disconnected':
        return 'Mất kết nối';
      default:
        return 'Chưa ghép máy';
    }
  }
</script>

<div class="khung-trang" data-id="khung-trang" data-feature="chung">
  <aside class="thanh-ben" data-id="thanh-ben" data-feature="chung" hidden={!mobileMenuOpen} use:slideChosen={{ key: currentPage, chosen: '.muc-menu.dang-chon' }}>
    <div class="logo" data-id="logo" data-feature="chung">
      <img class="logo-dau" src="/logo.png" alt="" />
      <div class="logo-chu">
        Self Manager
        {#if settings.owner_name}
          <small>{settings.owner_name}</small>
        {/if}
      </div>
    </div>

    <button
      class="muc-menu"
      class:dang-chon={currentPage === 'actually-output'}
      data-id="menu-actually-output"
      onclick={() => navigateTo('actually-output')}
    ><span class="bieu-tuong"><AreaIcon area="actually-output" glyph="◩" /></span>Actually Output</button>

    <button
      class="muc-menu"
      class:dang-chon={currentPage === 'pomodoro'}
      data-id="menu-pomodoro"
      onclick={() => navigateTo('pomodoro')}
    ><span class="bieu-tuong"><AreaIcon area="pomodoro" glyph="⏱" /></span>Pomodoro</button>

    <button
      class="muc-menu"
      class:dang-chon={currentPage === 'thoi-khoa-bieu'}
      data-id="menu-thoi-khoa-bieu"
      onclick={() => navigateTo('thoi-khoa-bieu')}
    ><span class="bieu-tuong"><AreaIcon area="timetable" glyph="▦" /></span>Thời khóa biểu</button>

    <button
      class="muc-menu"
      class:dang-chon={currentPage === 'lo-trinh'}
      data-id="menu-lo-trinh"
      onclick={() => navigateTo('lo-trinh')}
    ><span class="bieu-tuong"><AreaIcon area="roadmap" glyph="🧭" /></span>Lộ trình dài hạn</button>

    <button
      class="muc-menu"
      class:dang-chon={currentPage === 'muc-tieu'}
      data-id="menu-muc-tieu"
      onclick={() => navigateTo('muc-tieu')}
    ><span class="bieu-tuong"><AreaIcon area="goals" glyph="◎" /></span>Mục tiêu</button>

    <button
      class="muc-menu"
      class:dang-chon={currentPage === 'nhat-ky'}
      data-id="menu-nhat-ky"
      onclick={() => navigateTo('nhat-ky')}
    ><span class="bieu-tuong"><AreaIcon area="diary" glyph="✎" /></span>Nhật ký</button>

    <button
      class="muc-menu"
      class:dang-chon={currentPage === 'ghi-chu'}
      data-id="menu-ghi-chu"
      onclick={() => navigateTo('ghi-chu')}
    ><span class="bieu-tuong"><AreaIcon area="notes" glyph="▤" /></span>Ghi chú</button>

    <button
      class="muc-menu muc-menu-day"
      class:dang-chon={currentPage === 'cai-dat'}
      data-id="menu-cai-dat"
      onclick={() => navigateTo('cai-dat')}
    ><span class="bieu-tuong"><AreaIcon area="settings" glyph="⚙" /></span>Cài đặt</button>

  </aside>

  <main class="vung-chinh" data-id="vung-chinh" data-feature="chung">
    <header class="dau-trang" data-id="dau-trang" data-feature="chung">
      <div class="hang">
        <button
          class="nut-icon nut-menu-dt"
          data-id="nut-mo-menu"
          onclick={() => (mobileMenuOpen = !mobileMenuOpen)}
        >☰</button>
        <div data-id="ngay-hom-nay" data-feature="chung">
          <span class="ngay">{formatHeaderDate(appInfo.today, appInfo.weekday)}</span>
          <span class="nho an-dt">· Tuần {appInfo.iso_week}</span>
        </div>
      </div>
      <div class="hang">
        <span
          class="chip"
          class:chip-xanh={sync.state === 'synced'}
          data-id="trang-thai-dong-bo"
          title={syncText()}
          aria-label={syncText()}
        >
          <span class="den" class:den-xanh={sync.state === 'synced'} class:den-xam={sync.state !== 'synced'}></span>
          <span class="an-dt">{syncText()}</span>
        </span>
        <button
          class="chip chip-vang"
          style="border:0;cursor:pointer"
          data-id="chip-dem-pomo"
          onclick={() => navigateTo('pomodoro')}
        >⏱ {sessionsToday}/4 phiên</button>
      </div>
    </header>

    {#if currentPage === 'actually-output'}
      <ActuallyOutputPage />
    {:else if currentPage === 'pomodoro'}
      <PomodoroPage onTimerUpdated={(tm: Timer) => (sessionsToday = tm.sessions_today)} />
    {:else if currentPage === 'thoi-khoa-bieu'}
      <TimetablePage onNavigateSettings={() => navigateTo('cai-dat')} />
    {:else if currentPage === 'lo-trinh'}
      <RoadmapPage bind:this={roadmapRef} onNavigateSettings={() => navigateTo('cai-dat')} />
    {:else if currentPage === 'muc-tieu'}
      <GoalsPage
        onGoalToRoadmap={async (title: string) => {
          await navigateTo('lo-trinh');
          roadmapRef?.openNewWithTitle(title);
        }}
      />
    {:else if currentPage === 'nhat-ky'}
      <DiaryPage bind:this={diaryRef} />
    {:else if currentPage === 'ghi-chu'}
      <NotesPage bind:this={notesRef} />
    {:else}
      <SettingsPage
        onSettingsChanged={(s, sy) => {
          settings = s;
          sync = sy;
        }}
      />
    {/if}
  </main>
</div>

<ConfirmDialog />
<MissingNoteFiles hold={welcomeOpen} />

{#if welcomeOpen}
  <div class="o-bat-len" out:fadeOut data-id="o-chao-mung">
    <div class="o-bat-len-than" role="dialog" aria-modal="true" aria-labelledby="o-chao-mung-tieu-de">
      <div class="o-bat-len-dau">
        <h2 id="o-chao-mung-tieu-de">Chào bạn đến với Self Manager</h2>
        <button class="nut-icon" onclick={() => finishWelcome(false)} aria-label="Đóng">✕</button>
      </div>
      <div class="o-bat-len-noi">
        <p class="mo-ta">Mọi dữ liệu đều nằm trên máy của bạn, không cần tài khoản. Bạn muốn hiển thị tên gì ở góc trái?</p>
        <input class="o-dien" placeholder="Ví dụ: Trung (có thể bỏ qua)" bind:value={welcomeName} onkeydown={(e) => { if (e.key === 'Enter') finishWelcome(true); }} />
      </div>
      <div class="o-bat-len-cuoi">
        <button class="nut-phu" onclick={() => finishWelcome(false)}>Bỏ qua</button>
        <button class="nut" onclick={() => finishWelcome(true)}>Bắt đầu</button>
      </div>
    </div>
  </div>
{/if}

<UpdateNotice hold={timerRunning || welcomeOpen} beforeInstall={async () => { await diaryRef?.flushAndLock(); await notesRef?.flush(); }} />

{#if toastState.visible}
  <div class="thong-bao-nho" transition:toastMove role="status">{toastState.message}</div>
{/if}
