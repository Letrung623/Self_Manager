import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';
import SettingsPage from '../pages/SettingsPage.svelte';
import { setApiTransport, type BackgroundStatus } from '../lib/api';
import { toastState } from '../lib/uiState.svelte';
import type { Settings } from '../lib/types';
import { appError, fakeCore } from './fakeCore';

afterEach(() => {
  cleanup();
  setApiTransport(null);
});

const RANGE_ERROR = 'Thời gian báo trước phải từ 1 đến 180 phút';

/** A core that keeps settings, as the real one does. */
function settingsCore(background: Omit<BackgroundStatus, 'notifications_blocked'>, blocked = false) {
  let settings: Settings = {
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
  return fakeCore({
    'settings.get': () => settings,
    'settings.update': ({ patch }) => {
      const p = patch as Partial<Settings>;
      const n = p.remind_events_minutes;
      if (n !== undefined && (n < 1 || n > 180)) throw appError('VALIDATION', RANGE_ERROR);
      return (settings = { ...settings, ...p });
    },
    'diary.status': () => ({ state: 'none', has_recovery_code: false, retry_after_s: 0 }),
    'sync.status': () => ({ state: 'unpaired', this_device_name: 'PC', devices: [], problem: 'none', problem_device_id: null }),
    'background.status': () => ({ ...background, notifications_blocked: blocked }),
    'background.set': ({ enabled }) => ({ available: true, enabled, notifications_blocked: blocked }),
    'system.openSettings': () => ({})
  });
}

const EVENTS = 'Nhắc lịch trong thời khoá biểu';
const DEADLINES = 'Nhắc hạn chót';
const BACKGROUND = 'Chạy ngầm và tự mở cùng Windows';
const box = (name: string) => screen.getByRole('checkbox', { name }) as HTMLInputElement;
const minutes = () => screen.getByLabelText('Báo trước (phút)') as HTMLInputElement;

describe('Reminder settings', () => {
  it('has every kind on, 15 minutes ahead, until the owner changes it', async () => {
    const core = settingsCore({ available: true, enabled: true });
    render(SettingsPage);
    await waitFor(() => expect(box(BACKGROUND).checked).toBe(true));
    expect([box(EVENTS).checked, box(DEADLINES).checked, minutes().value]).toEqual([true, true, '15']);

    await fireEvent.click(box(DEADLINES));
    await waitFor(() => expect(core.inputsOf('settings.update')).toEqual([{ patch: { remind_deadlines: false } }]));
    expect(box(EVENTS).checked).toBe(true);
    expect(minutes().disabled).toBe(false);

    await fireEvent.click(box(EVENTS));
    await waitFor(() => expect(minutes().disabled).toBe(true));
  });

  it('saves the minutes, and puts the stored number back when it is refused', async () => {
    const core = settingsCore({ available: false, enabled: false });
    render(SettingsPage);
    await waitFor(() => expect(core.inputsOf('settings.get')).toHaveLength(1));
    await fireEvent.change(minutes(), { target: { value: '30' } });
    await waitFor(() => expect(core.inputsOf('settings.update')).toEqual([{ patch: { remind_events_minutes: 30 } }]));

    for (const wrong of ['500', '']) {
      await fireEvent.change(minutes(), { target: { value: wrong } });
      await waitFor(() => expect(minutes().value).toBe('30'));
      expect(toastState.message).toBe(RANGE_ERROR);
    }
  });

  it('offers running in the background only where it exists', async () => {
    const core = settingsCore({ available: false, enabled: false });
    render(SettingsPage);
    await waitFor(() => expect(core.inputsOf('background.status')).toHaveLength(1));
    expect(screen.queryByRole('checkbox', { name: BACKGROUND })).toBeNull();
  });

  it('warns when the system blocks notifications, and stops once they are allowed', async () => {
    const core = settingsCore({ available: true, enabled: true }, true);
    render(SettingsPage);
    await fireEvent.click(await screen.findByRole('button', { name: 'Mở Cài đặt' }));
    expect(core.inputsOf('system.openSettings')).toEqual([{ kind: 'notifications' }]);

    settingsCore({ available: true, enabled: true });
    await fireEvent.focus(window);
    await waitFor(() => expect(screen.queryByText(/Thông báo đang bị tắt/)).toBeNull());
  });

  it('turns running in the background off', async () => {
    const core = settingsCore({ available: true, enabled: true });
    render(SettingsPage);
    await waitFor(() => expect(box(BACKGROUND).checked).toBe(true));
    await fireEvent.click(box(BACKGROUND));
    await waitFor(() => expect(core.inputsOf('background.set')).toEqual([{ enabled: false }]));
    await waitFor(() => expect(box(BACKGROUND).disabled).toBe(false));
    expect(box(BACKGROUND).checked).toBe(false);
  });
});
