import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const dialog = vi.hoisted(() => ({ save: vi.fn(), open: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => dialog);

import SettingsPage from '../pages/SettingsPage.svelte';
import TimetablePage from '../pages/TimetablePage.svelte';
import { setApiTransport } from '../lib/api';
import { aiDialogState, parseAiDialogRequest } from '../lib/aiDialog.svelte';
import { closeConfirm, confirmState, toastState } from '../lib/uiState.svelte';
import { fakeCore } from './fakeCore';

const byId = (id: string) => document.querySelector<HTMLElement>(`[data-id="${id}"]`);

const settingsCore = {
  'settings.get': () => ({ owner_name: null, prep_minutes: 10, work_minutes: 25, rest_minutes: 5, timer_mode: 'continuous', night_enabled: false, first_launch_done: true }),
  'diary.status': () => ({ state: 'none', has_recovery_code: false, retry_after_s: 0 }),
  'sync.status': () => ({ state: 'unpaired', this_device_name: 'PC', devices: [], problem: 'none', problem_device_id: null }),
  'errors.export': () => ({})
};

beforeEach(() => {
  dialog.save.mockReset();
  dialog.open.mockReset();
  aiDialogState.pending = null;
  closeConfirm();
});
afterEach(() => {
  cleanup();
  setApiTransport(null);
});

describe('dialog requests from an outside AI', () => {
  it('reads only the known dialogs from the event', () => {
    expect(parseAiDialogRequest({ dialog: 'backup_export', client: '  Claude Desktop ' })).toEqual({ dialog: 'backup_export', client: 'Claude Desktop' });
    expect(parseAiDialogRequest({ dialog: 'diary_export', client: 'x' })).toBeNull();
    expect(parseAiDialogRequest({ dialog: 'error_report' })).toEqual({ dialog: 'error_report', client: 'AI' });
    expect(parseAiDialogRequest(null)).toBeNull();
  });

  it('asks the user before opening the backup dialog', async () => {
    const core = fakeCore(settingsCore);
    aiDialogState.pending = { dialog: 'backup_export', client: 'Claude Desktop' };
    render(SettingsPage);
    await waitFor(() => expect(confirmState.open).toBe(true));
    expect(confirmState.body).toContain('🤖 Claude Desktop nhờ bạn lưu bản dự phòng');
    expect(confirmState.danger).toBe(false);
    expect(aiDialogState.pending).toBeNull();
    expect(byId('o-xuat-sao-luu')).toBeNull();
    await confirmState.onConfirm!();
    await waitFor(() => expect(byId('o-xuat-sao-luu')).toBeTruthy());
    // The password is typed by the user in the app's dialog; nothing was saved yet.
    expect(core.inputsOf('backup.export')).toEqual([]);
  });

  it('saves a backup without asking where, and names the file', async () => {
    const core = fakeCore({
      ...settingsCore,
      'backup.export': () => ({ warning: 'none', file_name: 'SelfManager-2026-12-25-090000.smbackup' })
    });
    render(SettingsPage);
    await fireEvent.click(await screen.findByRole('button', { name: 'Lưu bản dự phòng ra file' }));
    for (const label of ['Mật khẩu sao lưu', 'Nhập lại mật khẩu']) {
      await fireEvent.input(screen.getByLabelText(label), { target: { value: 'matkhau123' } });
    }
    await fireEvent.click(screen.getByRole('button', { name: 'Lưu' }));
    await waitFor(() => expect(byId('o-xuat-sao-luu')).toBeNull());
    expect(core.inputsOf('backup.export')).toEqual([{ password: 'matkhau123' }]);
    expect(dialog.save).not.toHaveBeenCalled();
    expect(toastState.message).toContain('Downloads: SelfManager-2026-12-25-090000.smbackup');
  });

  it('opens nothing when the user declines', async () => {
    fakeCore(settingsCore);
    aiDialogState.pending = { dialog: 'error_report', client: 'Cursor' };
    render(SettingsPage);
    await waitFor(() => expect(confirmState.open).toBe(true));
    closeConfirm();
    expect(dialog.save).not.toHaveBeenCalled();
  });

  it('saves the error report where the user picks after confirming', async () => {
    const core = fakeCore(settingsCore);
    dialog.save.mockResolvedValue('C:/Reports/loi.txt');
    aiDialogState.pending = { dialog: 'error_report', client: 'Cursor' };
    render(SettingsPage);
    await waitFor(() => expect(confirmState.open).toBe(true));
    await confirmState.onConfirm!();
    await waitFor(() => expect(core.inputsOf('errors.export')).toEqual([{ destination: 'C:/Reports/loi.txt' }]));
  });

  it('leaves a timetable request to the timetable page', async () => {
    fakeCore(settingsCore);
    aiDialogState.pending = { dialog: 'timetable_import', client: 'Claude Code' };
    render(SettingsPage);
    await new Promise((r) => setTimeout(r, 20));
    expect(confirmState.open).toBe(false);
    expect(aiDialogState.pending).toEqual({ dialog: 'timetable_import', client: 'Claude Code' });
  });

  it('lets the user pick a timetable file after confirming', async () => {
    const tt = { id: 't9', name: 'Nhập', created_at: 1, event_count: 0, is_active: false };
    const core = fakeCore({
      'timetable.list': () => ({ timetables: [] }),
      'category.list': () => ({ categories: [] }),
      'timetable.import': () => ({ timetable: tt, events: [], skipped: [] }),
      'timetable.get': () => ({ timetable: tt, events: [], can_activate: false })
    });
    dialog.open.mockResolvedValue('C:/lich.csv');
    aiDialogState.pending = { dialog: 'timetable_import', client: 'Claude Code' };
    render(TimetablePage);
    await waitFor(() => expect(confirmState.open).toBe(true));
    expect(confirmState.body).toContain('🤖 Claude Code nhờ bạn chọn file lịch');
    expect(dialog.open).not.toHaveBeenCalled();
    await confirmState.onConfirm!();
    await waitFor(() => expect(core.inputsOf('timetable.import')).toEqual([{ source: 'C:/lich.csv' }]));
    expect(dialog.open.mock.calls[0][0].filters).toEqual([{ name: 'Thời khóa biểu', extensions: ['xlsx', 'csv', 'ics', 'pdf'] }]);
  });
});
