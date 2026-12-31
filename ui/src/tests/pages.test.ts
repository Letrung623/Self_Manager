import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import App from '../App.svelte';
import AiSettings from '../components/AiSettings.svelte';
import LocalAiSettings from '../components/LocalAiSettings.svelte';
import DevicePairing from '../components/DevicePairing.svelte';
import ActuallyOutputPage from '../pages/ActuallyOutputPage.svelte';
import DiaryPage from '../pages/DiaryPage.svelte';
import PomodoroPage from '../pages/PomodoroPage.svelte';
import TimetablePage from '../pages/TimetablePage.svelte';
import CalendarScreen from '../mobile/CalendarScreen.svelte';
import { api, setApiTransport } from '../lib/api';
import { closeConfirm, confirmState, toastState } from '../lib/uiState.svelte';
import type { DataCopy, AiStatus, SmallTask, SyncStatus, Task, Timer } from '../lib/types';
import { appError, fakeCore } from './fakeCore';

afterEach(() => {
  cleanup();
  setApiTransport(null);
  vi.restoreAllMocks();
});

const byId = (id: string) => document.querySelector<HTMLElement>(`[data-id="${id}"]`)!;

const settings = {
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
};

const empty = {
  inbox: [] as Task[],
  deadline: [],
  important: [],
  minor: [],
  delegated: [],
  done: [],
  done_count: 0,
  done_next: null,
  pending_penalties: [] as unknown[]
};

describe('Actually Output', () => {
  const penalty = (id: string, text: string) => ({
    id,
    kind: 'task_default',
    source_id: 't',
    source_title: 'Nộp bài',
    text,
    due_at: 1,
    for_date: null,
    state: 'pending',
    created_at: 1
  });

  it('announces each penalty once, also after leaving the page', async () => {
    let pending = [penalty('p1', 'Nhịn trà sữa'), penalty('p2', 'Rửa chén')];
    fakeCore({
      'task.list': () => ({ ...empty, pending_penalties: pending }),
      'penalty.serve': ({ id }) => {
        pending = pending.filter((p) => p.id !== id);
        return {};
      }
    });
    render(ActuallyOutputPage);
    await waitFor(() => expect(byId('pk-noi-dung').textContent).toBe('Nhịn trà sữa'));
    await fireEvent.click(byId('pk-da-chiu'));
    await waitFor(() => expect(byId('pk-noi-dung').textContent).toBe('Rửa chén'));
    await fireEvent.click(byId('pk-de-sau'));
    cleanup();

    render(ActuallyOutputPage);
    await waitFor(() => expect(byId('dai-dang-chiu-phat').textContent).toContain('Rửa chén'));
    expect(byId('o-phat-kich-hoat')).toBeNull();
  });

  it('shows a task note when the pointer rests on its tile', async () => {
    const task = (id: string, note: string | null): Task => ({
      id,
      title: id,
      quadrant: 'important',
      due_at: null,
      link: null,
      note,
      reward: null,
      penalty: null,
      delegate_name: null,
      auto_pushed_from: null,
      overdue: false,
      completed_at: null,
      completed_from: null,
      source_goal_id: null,
      created_at: 1
    } as Task);
    fakeCore({
      'task.list': () => ({ ...empty, important: [task('Viết báo cáo', 'Gửi cô Lan trước 9h'), task('Đọc sách', null)] })
    });
    render(ActuallyOutputPage);
    await waitFor(() => expect(byId('Viết báo cáo')).toBeTruthy());
    const note = screen.getByRole('tooltip');
    expect(note.textContent).toBe('Gửi cô Lan trước 9h');
    expect(byId('Viết báo cáo').getAttribute('aria-describedby')).toBe(note.id);
    expect(byId('Đọc sách').hasAttribute('aria-describedby')).toBe(false);
  });

  it('says so when a new due date in the detail dialog sends the task to Deadline', async () => {
    toastState.visible = false;
    const task = { id: 't1', title: 'Hẹn', quadrant: 'important', due_at: null, created_at: 1 } as Task;
    let moved = false;
    fakeCore({
      'task.list': () => ({ ...empty, [moved ? 'deadline' : 'important']: [task] }),
      'task.update': () => {
        moved = true;
        return { ...task, quadrant: 'deadline' };
      }
    });
    render(ActuallyOutputPage);
    await fireEvent.click(await screen.findByRole('button', { name: 'Hẹn' }));
    await fireEvent.click(byId('ct-luu'));
    await waitFor(() =>
      expect(toastState).toMatchObject({ visible: true, message: 'Còn dưới 3 ngày nên việc vào thẳng ô Deadline' })
    );
  });

  it('deletes a task straight from its tile, the inbox and the done list', async () => {
    const task = (id: string, quadrant: Task['quadrant'], done = false): Task => ({
      id,
      title: id,
      quadrant,
      due_at: null,
      link: null,
      note: null,
      reward: null,
      penalty: null,
      delegate_name: null,
      auto_pushed_from: null,
      overdue: false,
      completed_at: done ? 1 : null,
      completed_from: done ? 'deadline' : null,
      source_goal_id: null,
      created_at: 1
    } as Task);
    let tasks = [task('Nhầm', 'deadline'), task('Chờ', 'inbox'), task('Cũ', 'deadline', true)];
    const deleted: string[] = [];
    fakeCore({
      'task.list': () => ({
        ...empty,
        inbox: tasks.filter((t) => t.quadrant === 'inbox'),
        deadline: tasks.filter((t) => t.quadrant === 'deadline' && !t.completed_at),
        done: tasks.filter((t) => t.completed_at),
        done_count: tasks.filter((t) => t.completed_at).length
      }),
      'task.delete': ({ id }) => {
        deleted.push(id as string);
        tasks = tasks.filter((t) => t.id !== id);
        return {};
      }
    });
    render(ActuallyOutputPage);
    await fireEvent.click(byId('nut-mo-da-xong'));
    for (const id of ['Nhầm', 'Chờ', 'Cũ']) {
      await waitFor(() => expect(byId(`nut-xoa-${id}`)).toBeTruthy());
      await fireEvent.click(byId(`nut-xoa-${id}`));
      expect(confirmState.open).toBe(true);
      expect(confirmState.body).toContain(`“${id}”`);
      await confirmState.onConfirm!();
      await waitFor(() => expect(byId(`nut-xoa-${id}`)).toBeNull());
    }
    expect(deleted).toEqual(['Nhầm', 'Chờ', 'Cũ']);
  });
});

describe('Typing the next task while one is being saved', () => {
  const list = { date: '', items: [], total: 0, done: 0, current_id: null, can_undo: false, reward_text: null };
  const boxes = [
    { page: ActuallyOutputPage, box: 'o-nhap-nhanh', add: 'nut-them-nhanh', create: 'task.create' },
    { page: PomodoroPage, box: 'o-them-viec-nho', add: 'nut-them-viec-nho', create: 'smallTask.create' }
  ];

  for (const { page, box, add, create } of boxes) {
    it(`keeps what is typed in ${box}, and gives a refused title back`, async () => {
      let answer: { done: (v: unknown) => void; refuse: (e: unknown) => void };
      const core = fakeCore({
        'task.list': () => empty,
        'smallTask.list': () => list,
        'settings.get': () => settings,
        'timer.get': () => ({ status: 'idle', phase: null, mode: 'continuous', cycle: 1, phase_total_ms: 0, remaining_ms: 0, phase_ends_at: null, sessions_today: 0, focus_minutes_today: 0, alarm_ready: true }),
        [create]: () => new Promise((done, refuse) => (answer = { done, refuse }))
      });
      render(page as typeof PomodoroPage);
      await waitFor(() => expect(byId(box)).toBeTruthy());
      const input = () => byId(box) as HTMLInputElement;
      const type = (value: string) => fireEvent.input(input(), { target: { value } });

      await type('Một');
      await fireEvent.click(byId(add));
      await type('Hai');
      answer!.done(list);
      await new Promise((r) => setTimeout(r));
      expect(input().value).toBe('Hai');

      await fireEvent.click(byId(add));
      expect(input().value).toBe('');
      answer!.refuse(appError('VALIDATION', 'Không được'));
      await waitFor(() => expect(input().value).toBe('Hai'));
      expect(core.inputsOf(create).map((i) => i.title)).toEqual(['Một', 'Hai']);
    });
  }
});

const ROW_PX = 40;
const page = () => document.querySelector<HTMLElement>('[data-page]')!;
const targets = () => [...document.querySelectorAll<HTMLElement>('[data-drop]')];
const rowsOf = (list: string) =>
  [...document.querySelectorAll<HTMLElement>(`[data-drop="${list}"] [data-row]`)].map((r) => r.dataset.row);

/** jsdom does no layout: the lists stand side by side, 300 px apart, each with rows of 40 px from its top. */
function layOut() {
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(ROW_PX);
  vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
    const target = this.closest<HTMLElement>('[data-drop]');
    if (!target) return new DOMRect();
    const left = targets().indexOf(target) * 300;
    const row = this.closest('[data-row]');
    if (!row) return new DOMRect(left, 0, 200, 400);
    return new DOMRect(left, [...row.parentElement!.children].indexOf(row) * ROW_PX, 200, ROW_PX);
  });
}

const pointer = (type: string, on: Element, x: number, y: number) =>
  fireEvent(on, Object.assign(new MouseEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y, buttons: 1 }), { pointerId: 1, pointerType: 'mouse' }));
async function grab(id: string) {
  const row = document.querySelector(`[data-row="${id}"]`)!;
  const box = row.getBoundingClientRect();
  await pointer('pointerdown', row, box.x + 10, box.y + ROW_PX / 2);
}
const moveOver = (list: string, slot: number) =>
  pointer('pointermove', page(), targets().findIndex((t) => t.dataset.drop === list) * 300 + 20, slot * ROW_PX + ROW_PX / 2);
async function release() {
  await pointer('pointerup', page(), 0, 0);
  await new Promise((r) => setTimeout(r));
}

describe('Ordering and closing on Actually Output', () => {
  const task = (id: string, quadrant: Task['quadrant']): Task => ({
    id, title: id, quadrant, due_at: null, link: null, note: null, reward: null, penalty: null,
    delegate_name: null, auto_pushed_from: null, overdue: false, completed_at: null,
    completed_from: null, source_goal_id: null, created_at: 1
  });

  it('names the board a restored task really landed in', async () => {
    const done = { ...task('a', 'important'), completed_at: 1, completed_from: 'important' as const };
    fakeCore({
      'task.list': () => ({ ...empty, done: [done], done_count: 1 }),
      'task.restore': () => task('a', 'deadline')
    });
    render(ActuallyOutputPage);
    await waitFor(() => expect(byId('nut-mo-da-xong').textContent).toContain('1'));
    await fireEvent.click(byId('nut-mo-da-xong'));
    await fireEvent.click(await screen.findByText('↩ Hoàn lại'));
    await waitFor(() => expect(toastState.message).toBe('Đã trả “a” về ô Deadline'));
  });

  it('reorders inside a board without asking a due date again', async () => {
    const core = fakeCore({
      'task.list': () => ({ ...empty, important: [task('a', 'important'), task('b', 'important')], inbox: [task('c', 'inbox'), task('d', 'inbox')] }),
      'task.reorder': ({ id }) => task(id as string, 'important')
    });
    render(ActuallyOutputPage);
    await waitFor(() => expect(byId('a')).toBeTruthy());
    layOut();
    for (const [id, list] of [['b', 'important'], ['d', 'inbox']]) {
      await grab(id);
      await moveOver(list, 0);
      expect(rowsOf(list)).toEqual(id === 'b' ? ['b', 'a'] : ['d', 'c']);
      await release();
    }
    expect(byId('o-chon-han')).toBeNull();
    expect(core.inputsOf('task.reorder')).toEqual([
      { id: 'b', after_id: null },
      { id: 'd', after_id: null }
    ]);
  });

  it('opens a gap in the board under the pointer and saves the place it was dropped in', async () => {
    const core = fakeCore({
      'task.list': () => ({ ...empty, deadline: [task('a', 'deadline'), task('b', 'deadline')], delegated: [task('c', 'delegated')] }),
      'task.move': () => task('c', 'deadline'),
      'task.reorder': () => task('c', 'deadline')
    });
    render(ActuallyOutputPage);
    await waitFor(() => expect(byId('a')).toBeTruthy());
    layOut();
    await grab('c');
    await moveOver('deadline', 1);
    expect(rowsOf('deadline')).toEqual(['a', 'c', 'b']);
    expect(document.querySelector('[data-drop="deadline"]')!.classList.contains('tha-vao')).toBe(true);
    await release();
    await waitFor(() => expect(core.inputsOf('task.reorder')).toEqual([{ id: 'c', after_id: 'a' }]));
    expect(core.inputsOf('task.move')).toEqual([{ id: 'c', quadrant: 'deadline' }]);
  });

  it('keeps a task where it was dropped while its due date is asked, and takes it home on cancel', async () => {
    const core = fakeCore({ 'task.list': () => ({ ...empty, inbox: [task('a', 'inbox')], minor: [task('b', 'minor')] }) });
    render(ActuallyOutputPage);
    await waitFor(() => expect(byId('a')).toBeTruthy());
    layOut();
    await grab('a');
    await moveOver('minor', 0);
    await release();
    await waitFor(() => expect(byId('o-chon-han')).toBeTruthy());
    expect(rowsOf('minor')).toEqual(['a', 'b']);
    await fireEvent.click(byId('o-chon-han-huy'));
    await waitFor(() => expect(rowsOf('inbox')).toEqual(['a']));
    expect(core.inputsOf('task.move')).toEqual([]);
  });

  it('changes nothing on Escape or on a drop outside, and a plain click still opens the task', async () => {
    const core = fakeCore({ 'task.list': () => ({ ...empty, deadline: [task('a', 'deadline'), task('b', 'deadline')] }) });
    render(ActuallyOutputPage);
    await waitFor(() => expect(byId('a')).toBeTruthy());
    layOut();
    await grab('a');
    await moveOver('minor', 0);
    await fireEvent.keyDown(window, { key: 'Escape' });
    expect(rowsOf('deadline')).toEqual(['a', 'b']);
    await release();

    await grab('a');
    await moveOver('minor', 0);
    await pointer('pointermove', page(), 5000, 5000);
    expect(rowsOf('deadline')).toEqual(['a', 'b']);
    await release();
    expect(core.inputsOf('task.move')).toEqual([]);
    expect(byId('o-chon-han')).toBeNull();

    await new Promise((r) => setTimeout(r, 120));
    await pointer('pointerdown', byId('a'), 0, 0);
    await release();
    await fireEvent.click(screen.getByRole('button', { name: 'a' }));
    expect(byId('o-chi-tiet-viec')).toBeTruthy();
  });

  it('closes the detail window from its backdrop only', async () => {
    fakeCore({ 'task.list': () => ({ ...empty, deadline: [task('a', 'deadline')] }) });
    render(ActuallyOutputPage);
    await waitFor(() => expect(byId('a')).toBeTruthy());
    await fireEvent.click(screen.getByRole('button', { name: 'a' }));
    const backdrop = byId('o-chi-tiet-viec');

    await fireEvent.pointerDown(byId('ct-ten'));
    await fireEvent.click(backdrop);
    expect(byId('o-chi-tiet-viec')).toBeTruthy();

    await fireEvent.pointerDown(backdrop);
    await fireEvent.click(backdrop);
    expect(byId('o-chi-tiet-viec')).toBeNull();
  });
});

describe('Pomodoro', () => {
  it('drops a dragged row at the place of the target row', async () => {
    const row = (id: string): SmallTask => ({
      id,
      title: id,
      repeats_daily: false,
      done: false,
      reward: null,
      penalty: null
    });
    const items = [row('a'), row('b'), row('c')];
    const list = {
      date: '2026-12-17',
      items,
      total: 3,
      done: 0,
      current_id: 'a',
      can_undo: false,
      reward_text: null
    };
    const core = fakeCore({
      'smallTask.list': () => list,
      'smallTask.reorder': () => list,
      'settings.get': () => settings,
      'timer.get': () => ({
        status: 'idle',
        phase: null,
        mode: 'continuous',
        cycle: 1,
        phase_total_ms: 0,
        remaining_ms: 0,
        phase_ends_at: null,
        sessions_today: 0,
        focus_minutes_today: 0,
        alarm_ready: true
      })
    });
    render(PomodoroPage);
    await waitFor(() => expect(byId('a')).toBeTruthy());
    layOut();
    for (const [id, slot] of [['a', 1], ['a', 2], ['c', 0]] as const) {
      await grab(id);
      await moveOver('small', slot);
      await release();
    }
    expect(core.inputsOf('smallTask.reorder')).toEqual([
      { id: 'a', after_id: 'b' },
      { id: 'a', after_id: 'c' },
      { id: 'c', after_id: null }
    ]);
  });

  it('puts the old length back when a time box is left empty', async () => {
    const core = fakeCore({
      'smallTask.list': () => ({
        date: '2026-12-17', items: [], total: 0, done: 0, current_id: null, can_undo: false, reward_text: null
      }),
      'settings.get': () => settings,
      'settings.update': () => settings,
      'timer.get': () => idle
    });
    render(PomodoroPage);
    const box = await screen.findByLabelText<HTMLInputElement>('Số phút chuẩn bị');
    await waitFor(() => expect(box.value).toBe('10'));
    await fireEvent.input(box, { target: { value: ' ' } });
    await fireEvent.blur(box);
    await waitFor(() => expect(box.value).toBe('10'));
    expect(core.inputsOf('settings.update')).toEqual([]);
  });

  const idle: Timer = {
    status: 'idle',
    phase: null,
    mode: 'continuous',
    cycle: 1,
    phase_total_ms: 0,
    remaining_ms: 0,
    phase_ends_at: null,
    sessions_today: 0,
    focus_minutes_today: 0,
    alarm_ready: true
  };
  const prepPicked: Timer = {
    ...idle,
    status: 'waiting',
    phase: 'prep',
    phase_total_ms: 600_000,
    remaining_ms: 600_000
  };
  const openWith = async (timer: Timer) => {
    closeConfirm();
    let current = timer;
    const core = fakeCore({
      'smallTask.list': () => ({ date: '', items: [], total: 0, done: 0, current_id: null, can_undo: false, reward_text: null }),
      'settings.get': () => settings,
      'timer.get': () => current,
      'timer.select': (i) => (current = i.part === 'prep' ? prepPicked : idle)
    });
    render(PomodoroPage);
    await waitFor(() => expect(core.inputsOf('timer.get')).toHaveLength(1));
    return core;
  };
  const radio = (name: string) => screen.getByRole<HTMLInputElement>('radio', { name });
  const clock = () => byId('dong-ho-tron').textContent;

  it('starts on work and rest, and switches to preparation at once when nothing has started', async () => {
    const core = await openWith(idle);
    expect(radio('Làm + Nghỉ').checked).toBe(true);
    expect(clock()).toContain('Làm · phiên 1/4');
    expect(clock()).toContain('25:00');
    expect(byId('chon-che-do')).toBeTruthy();

    await fireEvent.click(radio('Chuẩn bị'));
    await waitFor(() => expect(radio('Chuẩn bị').checked).toBe(true));
    expect(core.inputsOf('timer.select')).toEqual([{ part: 'prep' }]);
    expect(confirmState.open).toBe(false);
    expect(clock()).toContain('10:00');
    expect(byId('chon-che-do')).toBeNull();
    expect(byId('nut-quay-lai')).toHaveProperty('disabled', true);
    expect(byId('nut-chay')).toHaveProperty('disabled', false);
  });

  it('asks before dropping a phase in progress, and cancelling keeps the running part', async () => {
    const core = await openWith({
      ...idle,
      status: 'running',
      phase: 'work',
      cycle: 2,
      phase_total_ms: 1_500_000,
      remaining_ms: 900_000,
      phase_ends_at: Date.now() + 900_000
    });
    await waitFor(() => expect(clock()).toContain('Làm · phiên 2/4'));

    await fireEvent.click(radio('Chuẩn bị'));
    expect(confirmState).toMatchObject({ open: true, title: 'Bỏ phần đang chạy?', danger: false });
    closeConfirm();
    expect(radio('Làm + Nghỉ').checked).toBe(true);
    expect(core.inputsOf('timer.select')).toEqual([]);

    await fireEvent.click(radio('Chuẩn bị'));
    await confirmState.onConfirm!();
    closeConfirm();
    await waitFor(() => expect(radio('Chuẩn bị').checked).toBe(true));
    expect(core.inputsOf('timer.select')).toEqual([{ part: 'prep' }]);
  });

  it('asks before leaving a later round even when it only waits to start', async () => {
    await openWith({ ...idle, status: 'waiting', phase: 'work', cycle: 2, phase_total_ms: 1_500_000, remaining_ms: 1_500_000 });
    await waitFor(() => expect(clock()).toContain('Làm · phiên 2/4'));
    await fireEvent.click(radio('Chuẩn bị'));
    expect(confirmState.open).toBe(true);
    closeConfirm();
  });
});

describe('Diary', () => {
  const status = (state: string) => ({ state, has_recovery_code: true, retry_after_s: 0 });
  const appState = { today: '2026-12-17', weekday: 4, iso_week: 51, platform: 'windows' };

  it('asks for both PINs when two diaries met', async () => {
    const core = fakeCore({
      'diary.status': () => status('needs_unify'),
      'app.state': () => appState,
      'diary.unify': () => {
        throw appError('AUTH_FAILED', 'Một trong hai mã PIN không đúng');
      }
    });
    render(DiaryPage);
    const own = await screen.findByLabelText('PIN của máy này');
    await fireEvent.input(own, { target: { value: '111111' } });
    await fireEvent.input(screen.getByLabelText('PIN của máy kia'), { target: { value: '222222' } });
    await fireEvent.click(byId('nut-gop-nhat-ky'));
    await screen.findByText('Một trong hai mã PIN không đúng');
    expect(core.inputsOf('diary.unify')).toEqual([{ own_pin: '111111', other_pin: '222222' }]);
  });

  it('offers the recovery code for a restored diary and keeps the PIN pad away', async () => {
    const core = fakeCore({
      'diary.status': () => status('needs_recovery'),
      'app.state': () => appState,
      'diary.recover': () => ({ today: '2026-12-17' }),
      'diary.get': () => ({ date: '2026-12-17', text: '', saved_at: null }),
      'diary.list': () => ({ lines: [], next: null })
    });
    render(DiaryPage);
    await waitFor(() => expect(byId('nut-nhap-ma-khoi-phuc')).toBeTruthy());
    expect(byId('ban-phim-pin')).toBeNull();
    await fireEvent.click(byId('nut-nhap-ma-khoi-phuc'));
    await fireEvent.input(byId('o-nhap-ma-khoi-phuc'), { target: { value: 'abcd efgh jkmn pqrs' } });
    for (const label of ['PIN mới (6 số)', 'Nhập lại PIN mới']) {
      await fireEvent.input(screen.getByLabelText(label), { target: { value: '333333' } });
    }
    await fireEvent.click(byId('kp-mo'));
    await waitFor(() => expect(byId('o-viet-nhat-ky')).toBeTruthy());
    expect(core.inputsOf('diary.recover')).toEqual([
      { code: 'ABCD-EFGH-JKMN-PQRS', new_pin: '333333' }
    ]);
  });

  async function typeThenOpenNewDay(save: () => unknown) {
    let today = '2026-12-17';
    const core = fakeCore({
      'diary.status': () => status('unlocked'),
      'app.state': () => ({ ...appState, today }),
      'diary.get': ({ date }) => ({ date, text: '', saved_at: null }),
      'diary.list': () => ({ lines: [], next: null }),
      'diary.save': save
    });
    const { component } = render(DiaryPage);
    await waitFor(() => expect(byId('o-viet-nhat-ky')).toBeTruthy());
    today = '2026-12-18';
    await component.reload();
    await fireEvent.input(byId('o-viet-nhat-ky'), { target: { value: 'câu cuối' } });
    await fireEvent.click(await screen.findByText(/Mở trang ngày mới/));
    return core;
  }

  it('saves what was just typed before it opens the new day', async () => {
    const core = await typeThenOpenNewDay(() => ({ saved_at: 1 }));
    await waitFor(() => expect(core.inputsOf('diary.get')).toContainEqual({ date: '2026-12-18' }));
    expect(core.inputsOf('diary.save')).toEqual([{ date: '2026-12-17', text: 'câu cuối' }]);
  });

  it('stays on the old page when that page cannot be saved', async () => {
    const core = await typeThenOpenNewDay(() => {
      throw appError('IO', 'Không lưu được');
    });
    await waitFor(() => expect(core.inputsOf('diary.save')).toHaveLength(1));
    await new Promise((r) => setTimeout(r, 0));
    expect(core.inputsOf('diary.get')).not.toContainEqual({ date: '2026-12-18' });
    expect((byId('o-viet-nhat-ky') as HTMLTextAreaElement).value).toBe('câu cuối');
  });
});

describe('Timetable', () => {
  it('stays on the import screen when data changes', async () => {
    const tt = { id: 't1', name: 'HK1', created_at: 1, event_count: 0, is_active: true };
    fakeCore({
      'timetable.list': () => ({ timetables: [tt] }),
      'category.list': () => ({ categories: [] }),
      'timetable.week': () => ({
        timetable: tt,
        week_start: '2026-12-14',
        today: '2026-12-17',
        events: [],
        categories: []
      })
    });
    const { component } = render(TimetablePage);
    await waitFor(() => expect(byId('trang-tkb-xem')).toBeTruthy());
    await component.reload('import');
    await component.reload();
    expect(byId('trang-tkb-nhap')).toBeTruthy();
  });

  const tt = { id: 't1', name: 'HK1', created_at: 1, event_count: 3, is_active: true };
  const cats = [
    { id: 'c1', name: 'Làm thêm', color: 1, in_use: true },
    { id: 'c2', name: 'Học máy', color: 7, in_use: true },
    { id: 'c3', name: 'Chưa xếp', color: 3, in_use: false }
  ];
  const event = (id: string, category_id: string, weekday: number, start: string, end: string) => ({
    id, timetable_id: 't1', category_id, weekday, start, end,
    note: null, source: 'manual', roadmap_item_id: null, needs_review: false, issues: []
  });
  const events = [
    event('e1', 'c1', 1, '05:00', '22:00'),
    event('e2', 'c2', 6, '07:30', '09:45'),
    event('e3', 'c1', 7, '23:00', '02:00')
  ];
  const weekCore = (extra: Parameters<typeof fakeCore>[0] = {}) =>
    fakeCore({
      'timetable.list': () => ({ timetables: [tt] }),
      'category.list': () => ({ categories: cats }),
      'timetable.get': () => ({ timetable: tt, events, can_activate: true }),
      'timetable.week': () => ({ timetable: tt, week_start: '2026-12-28', today: '2026-12-31', events, categories: cats }),
      'event.save': () => ({ event: events[0], moved: [] }),
      ...extra
    });

  it('draws an event of any length whole, also past midnight', async () => {
    weekCore();
    render(TimetablePage);
    await waitFor(() => expect(byId('e1')).toBeTruthy());
    const box = (id: string) => [parseFloat(byId(id).style.top), parseFloat(byId(id).style.height)];
    expect(box('e1')).toEqual([0, 17 * 48 - 2]);
    expect(box('e3')).toEqual([18 * 48, 3 * 48 - 2]);
    expect(byId('cot-7').contains(byId('e3'))).toBe(true);
  });

  it('tells the phone a long event is still going on later that day', async () => {
    weekCore();
    render(CalendarScreen, { onNavigateSettings: () => {} });
    await waitFor(() => expect(byId('ngay-1')).toBeTruthy());
    await fireEvent.click(byId('ngay-1'));
    expect(byId('buoi-morning').textContent).toContain('05:00–22:00');
    expect(byId('buoi-evening').textContent).toContain('Làm thêm đến 22:00');
    await fireEvent.click(byId('ngay-2'));
    expect(byId('buoi-evening').textContent).toContain('Trống');
  });

  const openEdit = async () => {
    render(TimetablePage);
    await waitFor(() => expect(byId('nut-chinh-sua-tkb')).toBeTruthy());
    await fireEvent.click(byId('nut-chinh-sua-tkb'));
    await waitFor(() => expect(byId('bang-su-kien')).toBeTruthy());
  };

  const reopenOther = async (failures: number) => {
    const other = { ...tt, id: 't2', name: 'HK2', is_active: false };
    let left = failures;
    const core = weekCore({
      'timetable.list': () => ({ timetables: [tt, other] }),
      'timetable.activate': () => ({ timetable: other, placements: [] }),
      'timetable.get': ({ id }) => {
        if (id === 't1') return { timetable: tt, events, can_activate: true };
        if (left-- > 0) throw appError('IO', 'Không đọc được lịch');
        return { timetable: other, events: [event('e9', 'c2', 2, '13:00', '15:00')], can_activate: true };
      }
    });
    await openEdit();
    await fireEvent.click(byId('nut-nhap-lai-lich'));
    await fireEvent.click((await screen.findAllByText('Mở lại'))[1]);
    return core;
  };

  it('loads a reopened timetable again when the first load fails', async () => {
    const core = await reopenOther(1);
    await waitFor(() => expect(byId('the-ngay-2').textContent).toContain('13:00–15:00'));
    expect(core.inputsOf('timetable.activate')).toEqual([{ id: 't2' }]);
  });

  it('shows the reopened timetable even when a reload of the previous one ends last', async () => {
    const other = { ...tt, id: 't2', name: 'HK2', is_active: false };
    let endReload = () => {};
    let slow = false;
    weekCore({
      'timetable.list': () => ({ timetables: [tt, other] }),
      'timetable.activate': () => ({ timetable: other, placements: [] }),
      'timetable.get': ({ id }) => {
        if (id === 't2') return { timetable: other, events: [event('e9', 'c2', 2, '13:00', '15:00')], can_activate: true };
        const old = { timetable: tt, events, can_activate: true };
        return slow ? new Promise((done) => (endReload = () => done(old))) : old;
      }
    });
    const { component } = render(TimetablePage);
    await waitFor(() => expect(byId('nut-chinh-sua-tkb')).toBeTruthy());
    await fireEvent.click(byId('nut-chinh-sua-tkb'));
    await waitFor(() => expect(byId('bang-su-kien')).toBeTruthy());
    slow = true;
    const reloading = component.reload();
    await fireEvent.click(byId('nut-nhap-lai-lich'));
    await fireEvent.click((await screen.findAllByText('Mở lại'))[1]);
    await waitFor(() => expect(byId('the-ngay-2').textContent).toContain('13:00–15:00'));
    endReload();
    await reloading;
    expect(byId('the-ngay-2').textContent).toContain('13:00–15:00');
    expect(byId('the-ngay-1').textContent).toContain('Trống');
  });

  it('lists skipped rows of the import only, and no row number it does not know', async () => {
    const other = { ...tt, id: 't2', name: 'HK2', is_active: false };
    weekCore({
      'timetable.list': () => ({ timetables: [tt, other] }),
      'timetable.activate': () => ({ timetable: tt, placements: [] }),
      'timetable.get': ({ id }) => ({ timetable: id === 't1' ? tt : other, events, can_activate: true }),
      'timetable.import': () => ({
        timetable: other,
        events,
        skipped: [
          { row: 2, text: 'Đồ án', reason: 'no_time' },
          { row: 0, text: 'Mạng', reason: 'duplicate' }
        ]
      })
    });
    const { component } = render(TimetablePage);
    await waitFor(() => expect(byId('nut-chinh-sua-tkb')).toBeTruthy());
    await component.reload('import');
    vi.spyOn(api, 'pickFile').mockResolvedValue('C:/lich.csv');
    await fireEvent.click(byId('nut-chon-file'));
    await waitFor(() => expect(byId('bang-su-kien')).toBeTruthy());
    const rows = () => [...document.querySelectorAll('li')].map((li) => li.textContent!.trim());
    expect(rows()).toEqual(['Dòng 2: Đồ án (không có thứ hoặc tiết)', 'Mạng (trùng dòng khác)']);
    await fireEvent.click(byId('nut-nhap-lai-lich'));
    await fireEvent.click((await screen.findAllByText('Mở lại'))[0]);
    await waitFor(() => expect(rows()).toEqual([]));
  });

  it('says why when a reopened timetable cannot be loaded', async () => {
    toastState.visible = false;
    await reopenOther(2);
    await waitFor(() => expect(toastState).toMatchObject({ visible: true, message: 'Không đọc được lịch' }));
  });

  it('groups the review by day and keeps an event without a day in sight', async () => {
    const undated = { ...event('e4', 'c2', 1, '08:00', '09:00'), weekday: null, issues: ['incomplete'] };
    weekCore({ 'timetable.get': () => ({ timetable: tt, can_activate: false, events: [undated, ...events] }) });
    await openEdit();
    expect(byId('the-ngay-1').textContent).toContain('05:00–22:00');
    expect(byId('the-ngay-2').textContent).toContain('Trống');
    expect(byId('the-ngay-chua-ro').textContent).toContain('Thiếu thông tin');
  });

  it('deletes an event from its own dialog, not from the one for a new event', async () => {
    const core = weekCore({ 'event.delete': () => ({}) });
    await openEdit();
    await fireEvent.click(byId('them-ngay-1'));
    expect(byId('sk-o-xoa')).toBeNull();
    await fireEvent.click(byId('sk-o-huy'));
    await fireEvent.click(byId('e2'));
    await fireEvent.click(byId('sk-o-xoa'));
    await confirmState.onConfirm!();
    closeConfirm();
    await waitFor(() => expect(core.inputsOf('event.delete')).toEqual([{ id: 'e2' }]));
    await waitFor(() => expect(byId('o-su-kien')).toBeNull());
  });

  it('adds a subject in a dialog, with the first unused colour and the name kept on an error', async () => {
    const core = weekCore({
      'category.save': () => {
        throw appError('CONFLICT', 'Đã có đầu việc tên “Học máy” rồi');
      }
    });
    await openEdit();
    await fireEvent.click(byId('nut-them-dau-viec'));
    expect(byId('dm-o-xoa')).toBeNull();
    await fireEvent.input(byId('dm-o-ten'), { target: { value: 'Học máy' } });
    await fireEvent.keyDown(byId('dm-o-ten'), { key: 'Enter' });
    await waitFor(() => expect(byId('o-danh-muc').textContent).toContain('Đã có đầu việc'));
    expect(core.inputsOf('category.save')).toEqual([{ name: 'Học máy', color: 2 }]);
    expect((byId('dm-o-ten') as HTMLInputElement).value).toBe('Học máy');
  });

  it('lights up one subject and lets go on a second click', async () => {
    weekCore();
    render(TimetablePage);
    await waitFor(() => expect(byId('loc-c2')).toBeTruthy());
    expect(byId('loc-c3')).toBeNull();
    const lit = () => ['e1', 'e2', 'e3'].filter((id) => byId(id).classList.contains('noi'));
    await fireEvent.click(byId('loc-c1'));
    expect(lit()).toEqual(['e1', 'e3']);
    expect(byId('loc-c1').getAttribute('aria-pressed')).toBe('true');
    await fireEvent.click(byId('loc-c2'));
    expect(lit()).toEqual(['e2']);
    await fireEvent.click(byId('loc-c2'));
    expect(lit()).toEqual([]);
  });

  it('picks hours on a 24-hour clock and says when the event ends the next day', async () => {
    const core = weekCore();
    render(TimetablePage);
    await waitFor(() => expect(byId('nut-chinh-sua-tkb')).toBeTruthy());
    await fireEvent.click(byId('nut-chinh-sua-tkb'));
    await waitFor(() => expect(byId('them-ngay-3')).toBeTruthy());
    await fireEvent.click(byId('them-ngay-3'));
    await fireEvent.change(byId('sk-o-bat-dau-gio'), { target: { value: '22' } });
    await fireEvent.change(byId('sk-o-ket-thuc-gio'), { target: { value: '01' } });
    expect(byId('sk-o-qua-dem').textContent).toContain('01:30 ngày hôm sau');
    await fireEvent.change(byId('sk-o-bat-dau-gio'), { target: { value: '05' } });
    await fireEvent.change(byId('sk-o-ket-thuc-gio'), { target: { value: '22' } });
    await fireEvent.change(byId('sk-o-ket-thuc-phut'), { target: { value: '00' } });
    expect(byId('sk-o-qua-dem')).toBeNull();
    await fireEvent.click(byId('sk-o-luu'));
    await waitFor(() => expect(core.inputsOf('event.save')).toMatchObject([{ weekday: 3, start: '05:00', end: '22:00' }]));
  });
});

describe('Device pairing', () => {
  const unpaired: SyncStatus = {
    state: 'unpaired',
    this_device_name: 'Laptop',
    devices: [],
    problem: 'none',
    problem_device_id: null
  };

  it('opens the network only on request and closes the offer when leaving', async () => {
    const core = fakeCore({
      'pair.offer': () => ({ qr_svg: '<svg data-id="qr-that"></svg>', expires_at: Date.now() + 300_000 }),
      'pair.stopOffer': () => ({})
    });
    render(DevicePairing, { sync: unpaired, onChanged: () => {} });
    expect(core.calls).toEqual([]);
    await fireEvent.click(byId('cd-hien-qr'));
    await waitFor(() => expect(byId('qr-that')).toBeTruthy());
    cleanup();
    expect(core.inputsOf('pair.stopOffer')).toHaveLength(1);
  });

  it('shows why the devices are apart', () => {
    fakeCore({});
    render(DevicePairing, {
      sync: {
        ...unpaired,
        state: 'disconnected',
        problem: 'version_mismatch',
        devices: [{ id: 'd1', name: 'Máy bàn', type: 'computer', connected: false, last_synced_at: null }]
      },
      onChanged: () => {}
    });
    expect(byId('cd-su-co-dong-bo').textContent).toBe('Hãy cập nhật app trên máy kia.');
    expect(byId('tb-d1').textContent).toContain('Máy bàn');
  });

  it('syncs on request and shows the sync log', async () => {
    const apart: SyncStatus = {
      ...unpaired,
      state: 'disconnected',
      problem: 'not_paired',
      devices: [{ id: 'd1', name: 'Máy bàn', type: 'computer', connected: false, last_synced_at: null }]
    };
    const at = new Date(2026, 11, 28, 9, 5).getTime();
    const core = fakeCore({
      'sync.allowNetwork': () => ({ allowed: true }),
      'sync.now': () => apart,
      'sync.log': () => ({
        entries: [
          { first_at: at - 60_000, last_at: at, count: 3, device_name: 'Máy bàn', kind: 'problem', reason: 'not_paired' },
          { first_at: at, last_at: at, count: 1, device_name: 'Máy bàn', kind: 'problem', reason: 'peer_unreachable:silent' },
          { first_at: at, last_at: at, count: 1, device_name: 'Máy bàn', kind: 'received', reason: null }
        ]
      })
    });
    const onChanged = vi.fn();
    render(DevicePairing, { sync: apart, onChanged });
    await fireEvent.click(byId('cd-dong-bo-ngay'));
    await waitFor(() => expect(onChanged).toHaveBeenCalled());
    expect(core.inputsOf('sync.now')).toHaveLength(1);
    expect(core.inputsOf('sync.log')).toHaveLength(0);

    const box = byId('cd-nhat-ky-dong-bo') as HTMLDetailsElement;
    box.open = true;
    await fireEvent(box, new Event('toggle'));
    await waitFor(() => expect(box.querySelectorAll('li')).toHaveLength(3));
    const [refused, silent, received] = [...box.querySelectorAll('li')].map((li) => li.textContent);
    expect(refused).toContain('28/12 09:05 (3 lần từ 09:04)');
    expect(refused).toContain('Máy kia đã gỡ ghép đôi');
    expect(silent).toContain('Máy kia ngừng trả lời');
    expect(received).toContain('Đã nhận dữ liệu mới');
  });

  it('explains when there is no camera', async () => {
    fakeCore({});
    render(DevicePairing, { sync: unpaired, onChanged: () => {} });
    await fireEvent.click(byId('cd-quet-qr'));
    await screen.findByText(/Không dùng được camera/);
  });
});

describe('App shell', () => {
  const WELCOME = 'Chào bạn đến với Self Manager';

  function firstRunCore(copy: DataCopy | null) {
    return fakeCore({
      'copies.offer': () => copy,
      'app.state': () => ({ today: '2026-12-18', weekday: 5, iso_week: 51, platform: 'windows' }),
      'settings.get': () => ({ ...settings, first_launch_done: false }),
      'sync.status': () => ({
        state: 'unpaired',
        this_device_name: 'Laptop',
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
        sessions_today: 0,
        focus_minutes_today: 0,
        alarm_ready: true
      }),
      'task.list': () => ({
        inbox: [],
        deadline: [],
        important: [],
        minor: [],
        delegated: [],
        done: [],
        done_count: 0,
        done_next: null,
        pending_penalties: []
      })
    });
  }

  it('shows the first-run welcome as a named modal dialog', async () => {
    firstRunCore(null);
    render(App);
    const dialog = await screen.findByRole('dialog', { name: WELCOME });
    expect(dialog.getAttribute('aria-modal')).toBe('true');
  });

  it('offers lost data first and welcomes only after a no', async () => {
    const core = firstRunCore({ name: '2026-12-17', saved_at: 0, tasks: 27, events: 23, diary_pages: 2 });
    render(App);
    await screen.findByRole('dialog', { name: 'Tìm thấy dữ liệu cũ của bạn' });
    await waitFor(() => expect(core.inputsOf('timer.get').length).toBeGreaterThan(0));
    expect(screen.queryByRole('dialog', { name: WELCOME })).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Hủy' }));
    await screen.findByRole('dialog', { name: WELCOME });
    expect(core.inputsOf('copies.restore')).toEqual([]);
  });

  it('welcomes the owner when the old data cannot be restored', async () => {
    firstRunCore({ name: '2026-12-17', saved_at: 0, tasks: 27, events: 23, diary_pages: 2 });
    render(App);
    await screen.findByRole('dialog', { name: 'Tìm thấy dữ liệu cũ của bạn' });
    await fireEvent.click(screen.getByRole('button', { name: 'Khôi phục' }));
    await screen.findByRole('dialog', { name: WELCOME });
  });
});

describe('AI image reading', () => {
  const providers = [
    { id: 'groq', label: 'Groq', default_model: 'qwen/qwen3.6-27b', regions: [] },
    { id: 'qwen', label: 'Qwen (Alibaba)', default_model: 'qwen3-vl-plus', regions: [{ id: 'intl', label: 'Quốc tế' }] }
  ] as AiStatus['providers'];
  const none: AiStatus = {
    configured: false, provider: null, region: null, model: null, key_hint: null,
    usable_here: false, retry_after_s: 0, tries_left: 10, providers,
    agents_here: true, agent: null, agent_name: null
  };

  it('sends the key once, clears it, and shows only the last four characters', async () => {
    const core = fakeCore({
      'ai.status': () => none,
      'ai.save': (i) => ({ ...none, configured: true, usable_here: true, provider: 'groq', model: i.model, key_hint: '9876' })
    });
    render(AiSettings);
    await waitFor(() => expect(byId('cd-ai-nhap-khoa')).toBeTruthy());
    await fireEvent.click(byId('cd-ai-nhap-khoa'));
    const key = byId('ai-khoa') as HTMLInputElement;
    expect(key.type).toBe('password');
    await fireEvent.input(key, { target: { value: 'gsk_secret_9876' } });
    await fireEvent.input(byId('ai-pin'), { target: { value: '246810' } });
    await fireEvent.input(byId('ai-pin-2'), { target: { value: '246810' } });
    await fireEvent.click(byId('ai-luu-khoa'));
    await waitFor(() => expect(byId('cd-ai-goi-y-khoa').textContent).toContain('••••9876'));
    expect(core.inputsOf('ai.save')).toEqual([
      { provider: 'groq', model: 'qwen/qwen3.6-27b', api_key: 'gsk_secret_9876', pin: '246810' }
    ]);
    expect(document.body.innerHTML).not.toContain('gsk_secret_9876');
  });

  it('explains why picture import is off without a key, and hides file import on a phone', async () => {
    fakeCore({
      'timetable.list': () => ({ timetables: [] }),
      'category.list': () => ({ categories: [] }),
      'app.state': () => ({ today: '2026-12-18', weekday: 5, iso_week: 51, version: '0.1.0', platform: 'android' }),
      'ai.status': () => none
    });
    render(TimetablePage);
    await waitFor(() => expect(document.querySelector('[data-id="nhap-file"]')).toBeNull());
    expect(byId('nhap-anh-ly-do').textContent).toContain('Cài đặt');
    expect(document.querySelector('[data-id="nut-chon-anh"]')).toBeNull();
  });

  it('scans for installed AI and lets the owner pick one that reads pictures', async () => {
    const core = fakeCore({
      'ai.status': () => none,
      'ai.agents': () => ({
        supported_here: true,
        chosen: null,
        agents: [
          { id: 'claude', name: 'Claude Code', installed: true, usable: true, note: null },
          { id: 'goose', name: 'Goose', installed: true, usable: false, note: 'Không đọc được ảnh' },
          { id: 'gemini', name: 'Gemini CLI', installed: false, usable: false, note: null }
        ]
      }),
      'ai.chooseAgent': (i) => ({ ...none, agent: i.id, agent_name: 'Claude Code' })
    });
    render(LocalAiSettings);
    await waitFor(() => expect(byId('cd-ai-quet')).toBeTruthy());
    await fireEvent.click(byId('cd-ai-quet'));
    await waitFor(() => expect(byId('cd-ai-danh-sach').textContent).toContain('Tìm thấy: Claude Code'));
    expect(document.querySelector('[data-id="cd-ai-gemini"]')).toBeNull();
    expect((byId('cd-ai-chon-goose') as HTMLButtonElement).disabled).toBe(true);
    await fireEvent.click(byId('cd-ai-chon-claude'));
    await waitFor(() => expect(byId('cd-ai-dang-dung').textContent).toContain('Claude Code'));
    expect(core.inputsOf('ai.chooseAgent')).toEqual([{ id: 'claude' }]);
  });

  it('hides installed AI on a phone and offers the chosen one for pictures on a laptop', async () => {
    fakeCore({ 'ai.status': () => ({ ...none, agents_here: false }) });
    render(LocalAiSettings);
    await new Promise((r) => setTimeout(r, 20));
    expect(document.querySelector('[data-id="cd-ai-tren-may"]')).toBeNull();
    cleanup();

    fakeCore({
      'timetable.list': () => ({ timetables: [] }),
      'category.list': () => ({ categories: [] }),
      'app.state': () => ({ today: '2026-12-18', weekday: 5, iso_week: 51, version: '0.1.0', platform: 'windows' }),
      'ai.status': () => ({ ...none, agent: 'claude', agent_name: 'Claude Code' })
    });
    render(TimetablePage);
    await waitFor(() => expect(byId('nhap-anh-ai-may').textContent).toContain('Claude Code'));
    expect(byId('nut-chon-anh')).toBeTruthy();
    expect(document.querySelector('[data-id="nhap-anh-ly-do"]')).toBeNull();
  });
});
