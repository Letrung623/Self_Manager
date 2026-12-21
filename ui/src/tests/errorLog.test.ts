import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

type Invoke = (cmd: string, args: { input?: unknown }) => Promise<unknown>;
const ipc = vi.hoisted(() => ({
  calls: [] as [string, { input?: unknown }][],
  reply: (async () => ({})) as Invoke
}));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args: { input?: unknown }) => {
    ipc.calls.push([cmd, args]);
    return ipc.reply(cmd, args);
  }
}));
const save = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/plugin-dialog', () => ({ save, open: vi.fn() }));

import SettingsPage from '../pages/SettingsPage.svelte';
import { api, recordUiError, setApiTransport, stackLocation } from '../lib/api';
import { fakeCore } from './fakeCore';

const DIARY = 'Hôm nay tôi buồn, PIN 123456';
const recorded = () => ipc.calls.filter(([cmd]) => cmd === 'errors_record').map(([, a]) => a.input);

beforeEach(() => {
  ipc.calls = [];
  ipc.reply = async () => ({});
});
afterEach(() => {
  cleanup();
  setApiTransport(null);
});

describe('Error log', () => {
  it('records a failed command by name and codes only, and rejects with the same error', async () => {
    const failure = { code: 'NOT_FOUND', message: DIARY, details: { reason: 'task_not_found', field: 'title' } };
    ipc.reply = async (cmd) => {
      if (cmd === 'errors_record') return {};
      throw failure;
    };
    expect(await api.smallTaskSetDone('id-1', true).catch((e) => e)).toBe(failure);
    expect(recorded()).toEqual([
      { source: 'command', command: 'small_task.set_done', code: 'NOT_FOUND', reason: 'task_not_found' }
    ]);
    expect(JSON.stringify(recorded())).not.toContain('123456');
  });

  it('does not wait for the record, and a failing record is neither recorded nor thrown', async () => {
    const failure = { code: 'IO', message: 'x', details: { reason: 'sqlx_io' } };
    ipc.reply = (cmd) =>
      cmd === 'errors_record' ? new Promise((_, reject) => setTimeout(() => reject('down'), 10)) : Promise.reject(failure);
    expect(await api.taskDelete('t').catch((e) => e)).toBe(failure);
    await new Promise((r) => setTimeout(r, 30));
    expect(recorded()).toHaveLength(1);
  });

  it('records nothing for a command that succeeds or under a test transport', async () => {
    await api.diaryLock();
    fakeCore({});
    await expect(api.diaryLock()).rejects.toBeTruthy();
    expect(recorded()).toEqual([]);
  });

  it('records a page error by its type and script position, never its message', () => {
    const message = `${DIARY}\n    at secret.js:9:9`;
    const err = new TypeError(message);
    err.stack = `TypeError: ${message}\n    at render (http://tauri.localhost/assets/index-B3x_k.js?v=2:12:345)\n    at http://tauri.localhost/assets/other.js:1:2`;
    recordUiError(err, stackLocation(err));
    expect(recorded()).toEqual([{ source: 'ui', reason: 'type_error', location: 'index-B3x_k.js:12:345' }]);
  });

  it('leaves an app error rejection to the command record', () => {
    recordUiError({ code: 'IO', message: DIARY, details: { reason: 'x' } });
    expect(recorded()).toEqual([]);
  });
});

describe('Settings error report', () => {
  it('saves the report where the owner picks', async () => {
    const core = fakeCore({
      'settings.get': () => ({ owner_name: null, prep_minutes: 10, work_minutes: 25, rest_minutes: 5, timer_mode: 'continuous', night_enabled: false, first_launch_done: true }),
      'diary.status': () => ({ state: 'none', has_recovery_code: false, retry_after_s: 0 }),
      'sync.status': () => ({ state: 'unpaired', this_device_name: 'PC', devices: [], problem: 'none', problem_device_id: null }),
      'errors.export': () => ({})
    });
    save.mockResolvedValue('C:/Reports/loi.txt');
    render(SettingsPage);
    await fireEvent.click(await screen.findByRole('button', { name: 'Xuất báo cáo lỗi' }));
    await waitFor(() => expect(core.inputsOf('errors.export')).toEqual([{ destination: 'C:/Reports/loi.txt' }]));
    expect(save.mock.calls[0][0].filters).toEqual([{ name: 'Văn bản', extensions: ['txt'] }]);
  });
});
