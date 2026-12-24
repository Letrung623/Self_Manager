import { cleanup, fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import UpdateNotice from '../components/UpdateNotice.svelte';
import UpdateSettings from '../components/UpdateSettings.svelte';
import { setApiTransport } from '../lib/api';
import { toastState } from '../lib/uiState.svelte';
import { appError, fakeCore } from './fakeCore';

const byId = (id: string) => document.querySelector<HTMLElement>(`[data-id="${id}"]`);
const windows = { available: true, enabled: true, version: '0.4.2', can_check: true, ready_version: '0.4.3' };

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  setApiTransport(null);
});

async function showNotice(props: { hold?: boolean; beforeInstall?: () => Promise<void> } = {}, status = {}) {
  vi.useFakeTimers();
  const core = fakeCore({
    'update.status': () => ({ ...windows, ...status }),
    'update.install': () => undefined
  });
  const page = render(UpdateNotice, { hold: false, beforeInstall: async () => {}, ...props });
  await vi.advanceTimersByTimeAsync(0);
  return { core, page };
}

describe('New version notice', () => {
  it('goes away by itself after 15 seconds without installing', async () => {
    const { core } = await showNotice();
    expect(byId('bao-ban-moi')!.textContent).toContain('Đã có bản 0.4.3');
    await vi.advanceTimersByTimeAsync(14_900);
    expect(byId('bao-ban-moi')).toBeTruthy();
    await vi.advanceTimersByTimeAsync(200);
    expect(byId('bao-ban-moi')).toBeNull();
    expect(core.inputsOf('update.install')).toHaveLength(0);
  });

  it('stays while the pointer is on it', async () => {
    await showNotice();
    await fireEvent.pointerEnter(byId('bao-ban-moi')!);
    await vi.advanceTimersByTimeAsync(60_000);
    expect(byId('bao-ban-moi')).toBeTruthy();
    await fireEvent.pointerLeave(byId('bao-ban-moi')!);
    await vi.advanceTimersByTimeAsync(15_100);
    expect(byId('bao-ban-moi')).toBeNull();
  });

  it('waits for the running timer, then shows for its full time', async () => {
    const { page } = await showNotice({ hold: true });
    await vi.advanceTimersByTimeAsync(60_000);
    expect(byId('bao-ban-moi')).toBeNull();
    await page.rerender({ hold: false });
    expect(byId('bao-ban-moi')).toBeTruthy();
    await vi.advanceTimersByTimeAsync(14_900);
    expect(byId('bao-ban-moi')).toBeTruthy();
  });

  it('saves the open diary page before it installs', async () => {
    const order: string[] = [];
    const { core } = await showNotice({
      beforeInstall: async () => {
        order.push(`saved, installs: ${core.inputsOf('update.install').length}`);
      }
    });
    await fireEvent.click(byId('nut-cap-nhat')!);
    await vi.advanceTimersByTimeAsync(0);
    expect(order).toEqual(['saved, installs: 0']);
    expect(core.inputsOf('update.install')).toHaveLength(1);
  });

  it('shows nothing when there is no new version or the switch is off', async () => {
    await showNotice({}, { ready_version: null });
    expect(byId('bao-ban-moi')).toBeNull();
    cleanup();
    await showNotice({}, { enabled: false });
    expect(byId('bao-ban-moi')).toBeNull();
  });
});

describe('Update settings on Windows', () => {
  it('checks now, then offers the version it found', async () => {
    fakeCore({
      'update.status': () => ({ ...windows, ready_version: null }),
      'update.check': () => windows
    });
    render(UpdateSettings);
    await waitFor(() => expect(byId('cd-kiem-tra-ban-moi')).toBeTruthy());
    await fireEvent.click(byId('cd-kiem-tra-ban-moi')!);
    await waitFor(() => expect(byId('cd-cai-ban-moi')).toBeTruthy());
    expect(byId('cd-cap-nhat')!.textContent).toContain('Đã có bản 0.4.3');
  });

  it('says why an install was refused', async () => {
    fakeCore({
      'update.status': () => windows,
      'update.install': () => {
        throw appError('CONFLICT', 'Pomodoro đang chạy.');
      }
    });
    render(UpdateSettings);
    await waitFor(() => expect(byId('cd-cai-ban-moi')).toBeTruthy());
    await fireEvent.click(byId('cd-cai-ban-moi')!);
    await waitFor(() => expect(toastState.message).toBe('Pomodoro đang chạy.'));
  });
});
