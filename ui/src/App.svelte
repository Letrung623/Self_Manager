<script lang="ts">
  import { onMount } from 'svelte';
  import { api, onEvents } from './lib/api';
  import Dialog from './components/Dialog.svelte';
  import { formatHeaderDate } from './lib/format';
  import { confirmState, orToast, toastState, showToast } from './lib/uiState.svelte';
  import { aiDialogState, parseAiDialogRequest } from './lib/aiDialog.svelte';
  import { askDiscard } from './lib/dismiss';
  import { offerLostData } from './lib/dataCopies';
  import { aiLinkedText, aiToolLabel, aiToolToasts } from './lib/aiTools';
  import type { McpActivity } from './lib/api';
  import { SETTINGS_BEFORE_LOAD, SYNC_BEFORE_LOAD } from './lib/types';
  import type { AppStateInfo, Settings, SyncStatus, Timer } from './lib/types';
  import { slideChosen, toastMove } from './lib/motion';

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

  const MENU = [
    { key: 'actually-output', area: 'actually-output', glyph: '◩', label: 'Actually Output' },
    { key: 'pomodoro', area: 'pomodoro', glyph: '⏱', label: 'Pomodoro' },
    { key: 'thoi-khoa-bieu', area: 'timetable', glyph: '▦', label: 'Thời khóa biểu' },
    { key: 'lo-trinh', area: 'roadmap', glyph: '🧭', label: 'Lộ trình dài hạn' },
    { key: 'muc-tieu', area: 'goals', glyph: '◎', label: 'Mục tiêu' },
    { key: 'nhat-ky', area: 'diary', glyph: '✎', label: 'Nhật ký' },
    { key: 'ghi-chu', area: 'notes', glyph: '▤', label: 'Ghi chú' },
    { key: 'cai-dat', area: 'settings', glyph: '⚙', label: 'Cài đặt' }
  ] as const;
  type PageKey = (typeof MENU)[number]['key'];

  const SYNC_TEXT: Record<SyncStatus['state'], string> = {
    unpaired: 'Chưa ghép máy',
    synced: 'Đã đồng bộ',
    syncing: 'Đang đồng bộ',
    disconnected: 'Mất kết nối'
  };

  let currentPage = $state<PageKey>('actually-output');
  let mobileMenuOpen = $state(false);

  let appInfo = $state<AppStateInfo>({
    today: '2026-12-16',
    weekday: 3,
    iso_week: 51,
    platform: 'windows'
  });
  let settings = $state<Settings>(SETTINGS_BEFORE_LOAD);
  let sync = $state<SyncStatus>(SYNC_BEFORE_LOAD);
  const syncText = $derived(SYNC_TEXT[sync.state]);
  let sessionsToday = $state(0);

  let welcomeOpen = $state(false);
  let lookingForLostData = true;
  let timerRunning = $state(true);
  let welcomeName = $state('');

  let diaryRef = $state<DiaryPage | undefined>(undefined);
  let notesRef = $state<NotesPage | undefined>(undefined);
  let roadmapRef = $state<RoadmapPage | undefined>(undefined);

  const DIARY_FLUSH_AFTER_MS = 55_000;
  let bgTimer: ReturnType<typeof setTimeout> | undefined;

  async function refreshShell() {
    await orToast(async () => {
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
    });
  }

  onMount(() => {
    const welcomeNext = () => {
      lookingForLostData = false;
      return refreshShell();
    };
    offerLostData(welcomeNext).then((asked) => (asked ? refreshShell() : welcomeNext()), welcomeNext);
    const unlisten = onEvents({
      data_changed: refreshShell,
      day_changed: refreshShell,
      timer_phase_ended: refreshShell,
      ai_dialog_request: (p) => {
        const req = parseAiDialogRequest(p);
        if (!req || confirmState.open || welcomeOpen) return;
        aiDialogState.pending = req;
        navigateTo(req.dialog === 'timetable_import' ? 'thoi-khoa-bieu' : 'cai-dat');
      },
      ai_activity: (p) => {
        const a = p as McpActivity;
        if (a.ok && aiToolToasts(a.tool)) showToast(`🤖 ${a.client} ${aiToolLabel(a.tool)}`);
      },
      ai_app_linked: (p) => showToast(aiLinkedText(p as { linked: string[]; restart: string[] }), 6000),
      sync_status_changed: (p) => (sync = (p as { status: SyncStatus }).status)
    });
    return () => {
      unlisten();
      clearTimeout(bgTimer);
    };
  });

  function onBlur() {
    clearTimeout(bgTimer);
    bgTimer = setTimeout(() => diaryRef?.flushAndLock(), DIARY_FLUSH_AFTER_MS);
  }

  async function navigateTo(target: PageKey) {
    const leavingDiary = currentPage === 'nhat-ky' && target !== 'nhat-ky';
    if (leavingDiary && diaryRef?.hasUnsavedEdit()) {
      askDiscard('Trang nhật ký cũ đang sửa chưa được lưu.', () => {
        diaryRef?.discardEdit();
        return navigateTo(target);
      });
      return;
    }
    if (currentPage === 'ghi-chu' && target !== 'ghi-chu' && !((await notesRef?.flush()) ?? true)) {
      askDiscard('Ghi chú đang mở chưa lưu được.', () => {
        notesRef?.discard();
        return navigateTo(target);
      });
      return;
    }
    if (leavingDiary) await diaryRef?.flushAndLock();
    currentPage = target;
    mobileMenuOpen = false;
    window.scrollTo(0, 0);
  }

  const finishWelcome = (saveName: boolean) =>
    orToast(async () => {
      settings = await api.settingsUpdate({
        ...(saveName ? { owner_name: welcomeName.trim() || null } : {}),
        first_launch_done: true
      });
      welcomeOpen = false;
    });
</script>

<svelte:window onblur={onBlur} onfocus={() => clearTimeout(bgTimer)} />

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

    {#each MENU as { key, area, glyph, label } (key)}
      <button
        class="muc-menu"
        class:muc-menu-day={key === 'cai-dat'}
        class:dang-chon={currentPage === key}
        data-id="menu-{key}"
        onclick={() => navigateTo(key)}
      ><span class="bieu-tuong"><AreaIcon {area} {glyph} /></span>{label}</button>
    {/each}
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
          title={syncText}
          aria-label={syncText}
        >
          <span class="den" class:den-xanh={sync.state === 'synced'} class:den-xam={sync.state !== 'synced'}></span>
          <span class="an-dt">{syncText}</span>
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
  <Dialog id="o-chao-mung" title="Chào bạn đến với Self Manager" closeLabel="Đóng" onClose={() => finishWelcome(false)}>
    <p class="mo-ta">Mọi dữ liệu đều nằm trên máy của bạn, không cần tài khoản. Bạn muốn hiển thị tên gì ở góc trái?</p>
    <input class="o-dien" placeholder="Ví dụ: Trung (có thể bỏ qua)" bind:value={welcomeName} onkeydown={(e) => { if (e.key === 'Enter') finishWelcome(true); }} />
    {#snippet footer()}
      <button class="nut-phu" onclick={() => finishWelcome(false)}>Bỏ qua</button>
      <button class="nut" onclick={() => finishWelcome(true)}>Bắt đầu</button>
    {/snippet}
  </Dialog>
{/if}

<UpdateNotice hold={timerRunning || welcomeOpen} beforeInstall={async () => { await diaryRef?.flushAndLock(); await notesRef?.flush(); }} />

{#if toastState.visible}
  <div class="thong-bao-nho" transition:toastMove role="status">{toastState.message}</div>
{/if}
