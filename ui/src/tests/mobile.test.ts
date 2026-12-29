import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import Root from '../Root.svelte';
import BackgroundSyncSettings from '../components/BackgroundSyncSettings.svelte';
import DevicePairing from '../components/DevicePairing.svelte';
import UpdateSettings from '../components/UpdateSettings.svelte';
import MobileApp from '../mobile/MobileApp.svelte';
import TodayScreen from '../mobile/TodayScreen.svelte';
import { HOLD_MS, checkMove, dropAsksDue, edgeScroll, edgeStep, swipeBoard } from '../mobile/moveTask';
import DiaryPage from '../pages/DiaryPage.svelte';
import { api, setApiTransport } from '../lib/api';
import { fromLocalDateAndTime } from '../lib/format';
import { closeConfirm, confirmState, toastState } from '../lib/uiState.svelte';
import type { Task } from '../lib/types';
import { appError, fakeCore } from './fakeCore';

vi.mock('@tauri-apps/plugin-barcode-scanner', () => ({
  Format: { QRCode: 'QR_CODE' },
  checkPermissions: async () => 'granted',
  requestPermissions: async () => 'granted',
  scan: async () => ({ content: 'sm-pair:abc', format: 'QR_CODE', bounds: null })
}));

afterEach(() => {
  cleanup();
  setApiTransport(null);
  localStorage.clear();
});

const byId = (id: string) => document.querySelector<HTMLElement>(`[data-id="${id}"]`);
const held = (el: HTMLElement) => waitFor(() => expect(el.classList.contains('nhac-len')).toBe(true));

describe('Dragging near an edge', () => {
  it('asks for the board on the side the finger moved to', () => {
    const box = { left: 0, right: 360 };
    expect(edgeStep(30, 180, box)).toBe(-1);
    expect(edgeStep(330, 180, box)).toBe(1);
    expect(edgeStep(180, 60, box)).toBe(0);
    expect(edgeStep(30, 40, box)).toBe(0);
  });

  it('scrolls faster the closer the finger is to the top or bottom', () => {
    const box = { top: 100, bottom: 700 };
    expect(edgeScroll(400, box)).toBe(0);
    expect(edgeScroll(110, box)).toBeLessThan(edgeScroll(170, box));
    expect(edgeScroll(170, box)).toBeLessThan(0);
    expect(edgeScroll(690, box)).toBeGreaterThan(0);
  });

  it('asks a due date only when the task has none that fits the board', () => {
    const day = 86_400_000;
    expect(dropAsksDue('deadline', null, 0)).toBe(false);
    expect(dropAsksDue('important', null, 0)).toBe(true);
    expect(dropAsksDue('minor', 2 * day, 0)).toBe(true);
    expect(dropAsksDue('minor', 4 * day, 0)).toBe(false);
  });
});

const emptyTasks = {
  inbox: [] as Task[],
  deadline: [] as Task[],
  important: [] as Task[],
  minor: [] as Task[],
  delegated: [] as Task[],
  done: [] as Task[],
  done_count: 0,
  done_next: null,
  pending_penalties: []
};

function task(id: string, title: string, extra: Partial<Task> = {}): Task {
  return {
    id,
    title,
    quadrant: 'inbox',
    due_at: null,
    link: null,
    note: null,
    reward: null,
    penalty: null,
    delegate_name: null,
    auto_pushed_from: null,
    overdue: false,
    completed_at: null,
    completed_from: null,
    source_goal_id: null,
    created_at: 1,
    ...extra
  };
}

function shellCore(platform: 'windows' | 'android', extra: Record<string, (i: Record<string, unknown>) => unknown> = {}) {
  return fakeCore({
    'app.state': () => ({ today: '2026-12-16', weekday: 3, iso_week: 51, platform }),
    'settings.get': () => ({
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
    }),
    'sync.status': () => ({
      state: 'synced',
      this_device_name: 'Điện thoại',
      devices: [],
      problem: 'none',
      problem_device_id: null
    }),
    'timer.get': () => ({
      status: 'idle',
      phase: null,
      mode: 'continuous',
      cycle: 1,
      phase_total_ms: 0,
      remaining_ms: 0,
      phase_ends_at: null,
      sessions_today: 2,
      focus_minutes_today: 50,
      alarm_ready: true
    }),
    'task.list': () => emptyTasks,
    ...extra
  });
}

describe('Shell selection', () => {
  it('shows the phone layout on Android', async () => {
    shellCore('android');
    render(Root, { isDev: false });
    await waitFor(() => expect(byId('thanh-tab')).toBeTruthy());
    expect(byId('thanh-ben')).toBeNull();
  });

  it('still shows the phone layout when the core is not ready on the first call', async () => {
    let calls = 0;
    shellCore('android', {
      'app.state': () => {
        calls += 1;
        if (calls === 1) throw appError('IO', 'state not managed');
        return { today: '2026-12-16', weekday: 3, iso_week: 51, platform: 'android' };
      }
    });
    render(Root, { isDev: false });
    await waitFor(() => expect(byId('thanh-tab')).toBeTruthy(), { timeout: 3000 });
    expect(byId('thanh-ben')).toBeNull();
  });

  it('keeps the desktop layout on Windows, even with the override in a release build', async () => {
    shellCore('windows');
    localStorage.setItem('sm-mobile', '1');
    render(Root, { isDev: false });
    await waitFor(() => expect(byId('thanh-ben')).toBeTruthy());
    expect(byId('thanh-tab')).toBeNull();
  });

  it('shows the phone layout on Windows in development when sm-mobile is 1', async () => {
    shellCore('windows');
    localStorage.setItem('sm-mobile', '1');
    render(Root, { isDev: true });
    await waitFor(() => expect(byId('thanh-tab')).toBeTruthy());
  });
});

describe('Phone navigation', () => {
  it('moves between the tabs and the pages under Thêm', async () => {
    shellCore('android', {
      'timetable.week': () => {
        throw { ...appError('NOT_FOUND', 'Chưa có lịch'), details: { reason: 'no_active_timetable' } };
      },
      'goal.tree': () => ({ goals: [] }),
      'roadmap.list': () => ({ items: [], figures: { total_min: 0, fixed_min: 0, roadmap_min: 0, free_min: 0 } }),
      'diary.status': () => ({ state: 'locked', has_recovery_code: true, retry_after_s: 0 })
    });
    render(MobileApp);
    await waitFor(() => expect(byId('chip-dem-pomo')!.textContent).toContain('2/4 phiên'));
    expect(byId('dau-trang')!.textContent).toContain('Thứ Tư, 16/12');
    expect(byId('dau-trang')!.textContent).toContain('Tuần 51 · đã đồng bộ');
    expect(byId('trang-hom-nay')).toBeTruthy();

    await fireEvent.click(byId('tab-lich')!);
    await waitFor(() => expect(byId('lich-trong')).toBeTruthy());
    expect(byId('tab-lich')!.getAttribute('aria-current')).toBe('page');

    await fireEvent.click(byId('tab-them')!);
    await waitFor(() => expect(byId('di-muc-tieu')!.textContent).toContain('0 mục tiêu năm'));
    expect(byId('di-nhat-ky')!.textContent).toContain('Đang khóa');

    await fireEvent.click(byId('di-muc-tieu')!);
    expect(byId('trang-muc-tieu')).toBeTruthy();
    expect(byId('tab-them')!.getAttribute('aria-current')).toBe('page');

    await fireEvent.click(byId('nut-ve-them')!);
    expect(byId('trang-them')).toBeTruthy();

    await fireEvent.click(byId('tab-hom-nay')!);
    expect(byId('trang-hom-nay')).toBeTruthy();
  });
});

describe('Move sheet', () => {
  const now = new Date(2026, 11, 16, 10, 0).getTime();

  it('asks a due date for Quan trọng and Không quan trọng lắm only', () => {
    expect(checkMove('important', '', '21:00', null, now)).toEqual({ ok: false, error: 'Ô này bắt buộc có hạn chót' });
    expect(checkMove('minor', '2026-12-15', '21:00', null, now)).toEqual({ ok: false, error: 'Hạn chót phải ở tương lai' });
    expect(checkMove('deadline', '', '21:00', null, now)).toEqual({ ok: true, dueAt: undefined });
    expect(checkMove('delegated', '', '', null, now)).toEqual({ ok: true, dueAt: undefined });
    expect(checkMove('important', '', '21:00', now + 1000, now)).toEqual({ ok: true, dueAt: undefined });
    expect(checkMove('important', '2026-12-30', '', null, now)).toEqual({
      ok: true,
      dueAt: new Date(2026, 11, 30, 21, 0).getTime()
    });
  });

  it('places a waiting task, blocks a missing due date, and reports the 3-day push', async () => {
    const waiting = task('t1', 'Gửi CV thực tập');
    const core = fakeCore({
      'task.list': () => ({ ...emptyTasks, inbox: [waiting] }),
      'task.move': ({ quadrant }) => ({ ...waiting, quadrant: quadrant === 'important' ? 'deadline' : quadrant })
    });
    render(TodayScreen);
    await waitFor(() => expect(byId('cho-xep-t1')).toBeTruthy());

    await fireEvent.click(byId('cho-xep-t1')!);
    expect(screen.getByRole('dialog', { name: 'Xếp vào ô nào?' })).toBeTruthy();
    expect((byId('s-gio') as HTMLInputElement).value).toBe('21:00');

    await fireEvent.click(byId('s-o-quan-trong')!);
    await fireEvent.click(byId('s-luu')!);
    expect(byId('s-loi')!.textContent).toBe('Ô này bắt buộc có hạn chót');
    expect(core.inputsOf('task.move')).toEqual([]);

    const tomorrow = new Date(Date.now() + 24 * 3600_000);
    const date = `${tomorrow.getFullYear()}-${String(tomorrow.getMonth() + 1).padStart(2, '0')}-${String(tomorrow.getDate()).padStart(2, '0')}`;
    await fireEvent.input(byId('s-ngay')!, { target: { value: date } });
    await fireEvent.click(byId('s-luu')!);

    await waitFor(() => expect(core.inputsOf('task.move')).toHaveLength(1));
    expect(core.inputsOf('task.move')[0]).toEqual({
      id: 't1',
      quadrant: 'important',
      due_at: fromLocalDateAndTime(date, '21:00')
    });
    await waitFor(() => expect(toastState.message).toBe('Còn dưới 3 ngày nên việc vào thẳng ô Deadline'));
    expect(byId('sheet-chuyen-o')).toBeNull();
  });
});

describe('Swipe and drag on Actually Output', () => {
  const selected = () => document.querySelector('[data-id^="tab-o-"][aria-selected="true"]')?.getAttribute('data-id');

  it('turns a horizontal swipe into the next or previous board', () => {
    expect(swipeBoard('deadline', -80, 5)).toBe('important');
    expect(swipeBoard('important', 80, 5)).toBe('deadline');
    expect(swipeBoard('delegated', -80, 0)).toBeNull();
    expect(swipeBoard('deadline', 80, 0)).toBeNull();
    expect(swipeBoard('deadline', -30, 0)).toBeNull();
    expect(swipeBoard('deadline', -80, 70)).toBeNull();
  });

  it('switches board when the list is swiped, without opening the task under the finger', async () => {
    const t = task('t9', 'Viết báo cáo', { quadrant: 'deadline' });
    const core = fakeCore({ 'task.list': () => ({ ...emptyTasks, deadline: [t] }) });
    render(TodayScreen);
    await waitFor(() => expect(byId('mo-viec-t9')).toBeTruthy());
    expect(selected()).toBe('tab-o-deadline');

    const row = byId('mo-viec-t9')!;
    await fireEvent.pointerDown(row, { clientX: 300, clientY: 200, pointerId: 1 });
    await fireEvent.pointerUp(row, { clientX: 180, clientY: 210, pointerId: 1 });
    await fireEvent.click(row);
    expect(selected()).toBe('tab-o-quan-trong');
    expect(screen.queryByRole('dialog')).toBeNull();

    await fireEvent.pointerDown(byId('khu-ma-tran')!, { clientX: 100, clientY: 200, pointerId: 2 });
    await fireEvent.pointerUp(byId('khu-ma-tran')!, { clientX: 220, clientY: 200, pointerId: 2 });
    expect(selected()).toBe('tab-o-deadline');
    expect(core.inputsOf('task.move')).toEqual([]);
  });

  it('leaves a swipe over a waiting task to the page', async () => {
    const core = fakeCore({ 'task.list': () => ({ ...emptyTasks, inbox: [task('t1', 'Đọc chương 3')] }) });
    render(TodayScreen);
    await waitFor(() => expect(byId('cho-xep-t1')).toBeTruthy());
    const chip = byId('cho-xep-t1')!;
    await fireEvent.pointerDown(chip, { clientX: 50, clientY: 600, pointerId: 3, button: 0 });
    await fireEvent.pointerMove(chip, { clientX: 52, clientY: 560, pointerId: 3 });
    await new Promise((r) => setTimeout(r, HOLD_MS + 50));
    expect(chip.classList.contains('nhac-len')).toBe(false);
    await fireEvent.pointerMove(chip, { clientX: 60, clientY: 400, pointerId: 3 });
    expect(byId('bong-keo')).toBeNull();
    expect(core.inputsOf('task.move')).toEqual([]);
  });

  it.each([
    ['left', 10, 'tab-o-deadline', 'deadline'],
    ['right', 350, 'tab-o-khong-qt', 'minor']
  ])('carries a held task over the %s side into the next board', async (_, x, tab, quadrant) => {
    const own = task('t1', 'Nộp NCKH', { quadrant: 'important', due_at: Date.now() + 10 * 86_400_000 });
    const core = fakeCore({
      'task.list': () => ({ ...emptyTasks, important: [own] }),
      'task.move': (input) => ({ ...own, quadrant: input.quadrant })
    });
    render(TodayScreen);
    await waitFor(() => expect(byId('tab-o-quan-trong')!.textContent).toContain('1'));
    await fireEvent.click(byId('tab-o-quan-trong')!);
    const matrix = byId('khu-ma-tran')!;
    matrix.getBoundingClientRect = () => new DOMRect(16, 100, 328, 400);
    document.elementFromPoint = (at) => (at > 16 && at < 344 ? matrix : document.body);
    const row = byId('viec-t1')!;
    await fireEvent.pointerDown(row, { clientX: 180, clientY: 200, pointerId: 7, button: 0 });
    await held(row);
    const page = byId('trang-hom-nay')!;
    await fireEvent.pointerMove(page, { clientX: x, clientY: 200, pointerId: 7 });
    await waitFor(() => expect(selected()).toBe(tab));
    await fireEvent.pointerUp(page, { clientX: x, clientY: 200, pointerId: 7 });
    delete (document as { elementFromPoint?: unknown }).elementFromPoint;
    await waitFor(() => expect(core.inputsOf('task.move')).toHaveLength(1));
    expect(core.inputsOf('task.move')[0]).toMatchObject({ id: 't1', quadrant });
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  async function dragChipOnto(chip: HTMLElement, target: HTMLElement) {
    // jsdom does no layout, so say which element is under the finger.
    document.elementFromPoint = () => target;
    await fireEvent.pointerDown(chip, { clientX: 50, clientY: 600, pointerId: 3, button: 0 });
    await held(chip);
    await fireEvent.pointerMove(chip, { clientX: 60, clientY: 400, pointerId: 3 });
    expect(byId('bong-keo')?.textContent).toBe(chip.textContent);
    await fireEvent.pointerUp(chip, { clientX: 60, clientY: 300, pointerId: 3 });
    await fireEvent.click(chip);
    delete (document as { elementFromPoint?: unknown }).elementFromPoint;
  }

  it('asks a due date when a waiting task is dropped on Quan trọng', async () => {
    const waiting = task('t1', 'Gửi CV thực tập');
    const core = fakeCore({ 'task.list': () => ({ ...emptyTasks, inbox: [waiting] }) });
    render(TodayScreen);
    await waitFor(() => expect(byId('cho-xep-t1')).toBeTruthy());

    await dragChipOnto(byId('cho-xep-t1')!, byId('tab-o-quan-trong')!);
    expect(screen.getByRole('dialog', { name: 'Xếp vào ô nào?' })).toBeTruthy();
    expect(byId('s-o-quan-trong')!.getAttribute('aria-pressed')).toBe('true');
    expect((byId('s-gio') as HTMLInputElement).value).toBe('21:00');
    expect(core.inputsOf('task.move')).toEqual([]);
  });

  it('moves a waiting task dropped on Nhờ người straight away', async () => {
    const waiting = task('t1', 'Nhờ An in tài liệu');
    const core = fakeCore({
      'task.list': () => ({ ...emptyTasks, inbox: [waiting] }),
      'task.move': ({ quadrant }) => ({ ...waiting, quadrant })
    });
    render(TodayScreen);
    await waitFor(() => expect(byId('cho-xep-t1')).toBeTruthy());

    await dragChipOnto(byId('cho-xep-t1')!, byId('tab-o-nho')!);
    await waitFor(() => expect(core.inputsOf('task.move')).toHaveLength(1));
    expect(core.inputsOf('task.move')[0]).toMatchObject({ id: 't1', quadrant: 'delegated' });
    expect(screen.queryByRole('dialog')).toBeNull();
    await waitFor(() => expect(toastState.message).toBe('Đã xếp vào ô Nhờ người khác'));
    expect(selected()).toBe('tab-o-nho');
  });

  it('still opens the sheet on a plain tap', async () => {
    fakeCore({ 'task.list': () => ({ ...emptyTasks, inbox: [task('t1', 'Đọc chương 3')] }) });
    render(TodayScreen);
    await waitFor(() => expect(byId('cho-xep-t1')).toBeTruthy());
    const chip = byId('cho-xep-t1')!;
    await fireEvent.pointerDown(chip, { clientX: 50, clientY: 600, pointerId: 4, button: 0 });
    await fireEvent.pointerUp(chip, { clientX: 51, clientY: 601, pointerId: 4 });
    await fireEvent.click(chip);
    expect(screen.getByRole('dialog', { name: 'Xếp vào ô nào?' })).toBeTruthy();
  });
});

describe('Deleting, closing and ordering on the phone', () => {
  const board = () => [task('a', 'Một', { quadrant: 'deadline' }), task('b', 'Hai', { quadrant: 'deadline' })];

  it('deletes a waiting task and a done one', async () => {
    const core = fakeCore({
      'task.list': () => ({
        ...emptyTasks,
        inbox: [task('t1', 'Gõ nhầm')],
        done: [task('t2', 'Cũ', { completed_at: 1, completed_from: 'deadline' })],
        done_count: 1
      }),
      'task.delete': () => ({})
    });
    render(TodayScreen);
    await waitFor(() => expect(byId('cho-xep-t1')).toBeTruthy());
    await fireEvent.click(byId('cho-xep-t1')!);
    await fireEvent.click(byId('s-xoa')!);
    expect(confirmState.body).toContain('“Gõ nhầm”');
    await confirmState.onConfirm!();
    await waitFor(() => expect(byId('sheet-chuyen-o')).toBeNull());
    await fireEvent.click(byId('nut-da-xong')!);
    await fireEvent.click(byId('nut-xoa-t2')!);
    await confirmState.onConfirm!();
    closeConfirm();
    expect(core.inputsOf('task.delete')).toEqual([{ id: 't1' }, { id: 't2' }]);
  });

  async function pullDown(sheet: HTMLElement, px: number) {
    const at = (y: number) => ({ touches: [{ clientX: 100, clientY: y }] });
    await fireEvent.touchStart(sheet, at(300));
    await fireEvent.touchMove(sheet, at(300 + px / 2));
    await fireEvent.touchMove(sheet, at(300 + px));
    await fireEvent.touchEnd(sheet, { touches: [] });
  }

  it('closes the sheet when it is pulled down, and asks first when something was typed', async () => {
    fakeCore({ 'task.list': () => ({ ...emptyTasks, deadline: board() }) });
    render(TodayScreen);
    await waitFor(() => expect(byId('mo-viec-a')).toBeTruthy());

    await fireEvent.click(byId('mo-viec-a')!);
    await pullDown(byId('sheet-chi-tiet-viec')!, 150);
    await waitFor(() => expect(byId('sheet-chi-tiet-viec')).toBeNull());
    expect(confirmState.open).toBe(false);

    await fireEvent.click(byId('mo-viec-a')!);
    await fireEvent.input(byId('ct-ten')!, { target: { value: 'Một sửa' } });
    await pullDown(byId('sheet-chi-tiet-viec')!, 150);
    expect(confirmState.title).toBe('Bỏ thay đổi?');
    expect(byId('sheet-chi-tiet-viec')).toBeTruthy();
    confirmState.onConfirm!();
    closeConfirm();
    await waitFor(() => expect(byId('sheet-chi-tiet-viec')).toBeNull());
  });

  it('reorders a board by holding a task and with Alt and the arrow keys', async () => {
    const core = fakeCore({
      'task.list': () => ({ ...emptyTasks, deadline: board() }),
      'task.reorder': ({ id }) => task(id as string, '')
    });
    render(TodayScreen);
    await waitFor(() => expect(byId('viec-a')).toBeTruthy());
    document.elementFromPoint = () => byId('viec-b');
    await fireEvent.pointerDown(byId('viec-a')!, { clientX: 300, clientY: 200, pointerId: 5, button: 0 });
    await held(byId('viec-a')!);
    await fireEvent.pointerMove(byId('viec-a')!, { clientX: 300, clientY: 260, pointerId: 5 });
    await fireEvent.pointerUp(byId('viec-a')!, { clientX: 300, clientY: 260, pointerId: 5 });
    await fireEvent.click(byId('mo-viec-a')!);
    expect(screen.queryByRole('dialog')).toBeNull();
    delete (document as { elementFromPoint?: unknown }).elementFromPoint;
    await fireEvent.keyDown(byId('mo-viec-b')!, { key: 'ArrowUp', altKey: true });
    await waitFor(() =>
      expect(core.inputsOf('task.reorder')).toEqual([
        { id: 'a', after_id: 'b' },
        { id: 'b', after_id: null }
      ])
    );
  });

  it('opens the note a home screen widget asked for, or a new one', async () => {
    const targets = [{ id: 'n1' }, { id: null }];
    let resumed: (p: unknown) => void = () => {};
    vi.spyOn(api, 'onEvent').mockImplementation(async (name, cb) => {
      if (name === 'note_open') resumed = cb;
      return () => {};
    });
    const core = shellCore('android', {
      'smallTask.list': () => ({ items: [], done_count: 0, total: 0, can_undo: false }),
      'note.widgetTarget': () => ({ target: targets.shift() ?? null }),
      'note.list': () => ({ notes: [] }),
      'note.get': () => ({ id: 'n1', title: 'Đi chợ', body: '', version: 'v1', updated_at: 0 }),
      'note.showKeyboard': () => ({})
    });
    render(MobileApp);
    const name = () => (byId('gc-ten') as HTMLInputElement | null)?.value;
    await waitFor(() => expect(name()).toBe('Đi chợ'));
    expect(core.inputsOf('note.showKeyboard')).toEqual([]);
    resumed(null);
    await waitFor(() => expect(name()).toBe(''));
    await waitFor(() => expect(core.inputsOf('note.showKeyboard')).toHaveLength(1));
    resumed(null);
    await waitFor(() => expect(core.inputsOf('note.widgetTarget')).toHaveLength(3));
    expect(name()).toBe('');
    vi.restoreAllMocks();
  });

  it('swipes between the tabs, and past the last board', async () => {
    shellCore('android', {
      'smallTask.list': () => ({ items: [], done_count: 0, total: 0, can_undo: false })
    });
    render(MobileApp);
    await waitFor(() => expect(byId('chip-dem-pomo')!.textContent).toContain('2/4'));
    const swipe = async (el: HTMLElement, from: number, to: number) => {
      await fireEvent.pointerDown(el, { clientX: from, clientY: 300, pointerId: 6, isPrimary: true });
      await fireEvent.pointerMove(el, { clientX: (from + to) / 2, clientY: 300, pointerId: 6, isPrimary: true });
      await fireEvent.pointerUp(el, { clientX: to, clientY: 300, pointerId: 6, isPrimary: true });
    };
    const tab = () => document.querySelector('[data-id^="tab-"][aria-current="page"]')?.getAttribute('data-id');
    const main = document.querySelector<HTMLElement>('main.cuon')!;

    await swipe(main, 100, 300);
    expect(tab()).toBe('tab-hom-nay');
    await swipe(main, 300, 100);
    expect(tab()).toBe('tab-pomodoro');
    await swipe(main, 100, 300);
    expect(tab()).toBe('tab-hom-nay');

    for (let i = 0; i < 3; i++) {
      await swipe(byId('khu-ma-tran')!, 300, 100);
      expect(tab()).toBe('tab-hom-nay');
    }
    await swipe(byId('khu-ma-tran')!, 300, 100);
    expect(tab()).toBe('tab-pomodoro');
  });
});

describe('Self-update switch', () => {
  it('stays hidden where the app cannot update itself', async () => {
    const core = fakeCore({ 'update.status': () => ({ available: false, enabled: false, version: '0.1.0' }) });
    render(UpdateSettings);
    await waitFor(() => expect(core.calls).toHaveLength(1));
    expect(byId('cd-cap-nhat')).toBeNull();
  });

  it('shows the running version and turns the switch off', async () => {
    const core = fakeCore({
      'update.status': () => ({ available: true, enabled: true, version: '0.2.0' }),
      'update.set': ({ enabled }) => ({ available: true, enabled, version: '0.2.0' })
    });
    render(UpdateSettings);
    await waitFor(() => expect(byId('cd-cong-tac-cap-nhat')).toBeTruthy());
    const box = byId('cd-cong-tac-cap-nhat') as HTMLInputElement;
    expect(box.checked).toBe(true);
    expect(byId('cd-cap-nhat')!.textContent).toContain('Đang dùng bản 0.2.0');

    await fireEvent.click(box);
    await waitFor(() => expect(core.inputsOf('update.set')).toEqual([{ enabled: false }]));
    expect(box.checked).toBe(false);
  });

  it('explains why it stays off when Android permission is refused', async () => {
    fakeCore({
      'update.status': () => ({ available: true, enabled: false, version: '0.2.0' }),
      'update.set': () => ({ available: true, enabled: false, version: '0.2.0' })
    });
    render(UpdateSettings);
    await waitFor(() => expect(byId('cd-cong-tac-cap-nhat')).toBeTruthy());
    await fireEvent.click(byId('cd-cong-tac-cap-nhat')!);
    await waitFor(() => expect(byId('cd-cap-nhat-loi')).toBeTruthy());
    expect((byId('cd-cong-tac-cap-nhat') as HTMLInputElement).checked).toBe(false);
  });
});

describe('Background sync switch', () => {
  it('stays hidden off Android', async () => {
    const core = fakeCore({ 'backgroundSync.status': () => ({ available: false, enabled: false }) });
    render(BackgroundSyncSettings);
    await waitFor(() => expect(core.calls).toHaveLength(1));
    expect(byId('cd-dong-bo-nen')).toBeNull();
  });

  it('starts off and turns on, then off again', async () => {
    const core = fakeCore({
      'backgroundSync.status': () => ({ available: true, enabled: false }),
      'backgroundSync.set': ({ enabled }) => ({ available: true, enabled })
    });
    render(BackgroundSyncSettings);
    await waitFor(() => expect(byId('cd-cong-tac-dong-bo-nen')).toBeTruthy());
    const box = byId('cd-cong-tac-dong-bo-nen') as HTMLInputElement;
    expect(box.checked).toBe(false);
    expect(byId('cd-dong-bo-nen')!.textContent).toContain('Đồng bộ cả khi tắt màn hình');

    await fireEvent.click(box);
    await waitFor(() => expect(core.inputsOf('backgroundSync.set')).toEqual([{ enabled: true }]));
    await waitFor(() => expect(box.disabled).toBe(false));
    expect(box.checked).toBe(true);

    await fireEvent.click(box);
    await waitFor(() => expect(core.inputsOf('backgroundSync.set')).toEqual([{ enabled: true }, { enabled: false }]));
    await waitFor(() => expect(box.disabled).toBe(false));
    expect(box.checked).toBe(false);
  });

  it('shows the error and keeps the old state when the switch fails', async () => {
    fakeCore({
      'backgroundSync.status': () => ({ available: true, enabled: false }),
      'backgroundSync.set': () => {
        throw appError('NETWORK', 'Không bật được đồng bộ nền');
      }
    });
    render(BackgroundSyncSettings);
    await waitFor(() => expect(byId('cd-cong-tac-dong-bo-nen')).toBeTruthy());
    await fireEvent.click(byId('cd-cong-tac-dong-bo-nen')!);
    await waitFor(() => expect(toastState.message).toBe('Không bật được đồng bộ nền'));
    expect((byId('cd-cong-tac-dong-bo-nen') as HTMLInputElement).checked).toBe(false);
  });
});

describe('Diary on the phone', () => {
  const locked = () => ({ state: 'locked', has_recovery_code: true, retry_after_s: 0 });
  const handlers = {
    'diary.status': locked,
    'app.state': () => ({ today: '2026-12-16', weekday: 3, iso_week: 51, platform: 'android' }),
    'diary.unlock': () => ({ today: '2026-12-16' }),
    'diary.get': () => ({ date: '2026-12-16', text: '', saved_at: null }),
    'diary.list': () => ({ lines: [], next: null })
  };

  async function typeSix() {
    await waitFor(() => expect(byId('phim-1')).toBeTruthy());
    for (let i = 0; i < 6; i++) await fireEvent.click(byId('phim-1')!);
  }

  it('unlocks as soon as the sixth digit is typed', async () => {
    const core = fakeCore(handlers);
    render(DiaryPage, { autoSubmit: true });
    await typeSix();
    await waitFor(() => expect(core.inputsOf('diary.unlock')).toEqual([{ pin: '111111' }]));
  });

  it('still waits for Mở khóa on the desktop', async () => {
    const core = fakeCore(handlers);
    render(DiaryPage);
    await typeSix();
    expect(core.inputsOf('diary.unlock')).toEqual([]);
  });
});

describe('QR pairing on the phone', () => {
  it('reads the code with the system scanner and pairs', async () => {
    const core = fakeCore({
      'app.state': () => ({ today: '2026-12-16', weekday: 3, iso_week: 51, platform: 'android' }),
      'pair.accept': () => ({
        pairing_id: 'p1',
        state: 'paired',
        device: { id: 'd1', name: 'Laptop', type: 'computer', connected: true, last_synced_at: null }
      })
    });
    render(DevicePairing, {
      sync: { state: 'unpaired', this_device_name: 'Điện thoại', devices: [], problem: 'none', problem_device_id: null },
      onChanged: () => {}
    });
    await fireEvent.click(byId('cd-quet-qr')!);
    await waitFor(() => expect(core.inputsOf('pair.accept')).toEqual([{ qr: 'sm-pair:abc' }]));
    expect(byId('khung-camera')).toBeNull();
  });
});
