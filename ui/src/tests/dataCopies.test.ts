import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';
import ConfirmDialog from '../components/ConfirmDialog.svelte';
import { setApiTransport } from '../lib/api';
import { offerLostData } from '../lib/dataCopies';
import type { DataCopy } from '../lib/types';
import { closeConfirm } from '../lib/uiState.svelte';
import { fakeCore } from './fakeCore';

afterEach(() => {
  cleanup();
  closeConfirm();
  setApiTransport(null);
});

const core = (offer: DataCopy | null) =>
  fakeCore({ 'copies.offer': () => offer, 'copies.restore': () => undefined });

describe('Lost data', () => {
  it('names the copy and restores it when the owner agrees', async () => {
    const c = core({ name: '2026-12-24', saved_at: 0, tasks: 27, events: 23, diary_pages: 2 });
    render(ConfirmDialog);
    expect(await offerLostData(() => {})).toBe(true);
    await screen.findByText(/27 việc · 23 lịch · 2 trang nhật ký/);
    await fireEvent.click(screen.getByRole('button', { name: 'Khôi phục' }));
    await waitFor(() => expect(c.inputsOf('copies.restore')).toEqual([{ name: '2026-12-24' }]));
  });

  it('asks a new user nothing', async () => {
    core(null);
    render(ConfirmDialog);
    expect(await offerLostData(() => {})).toBe(false);
    expect(screen.queryByRole('dialog')).toBeNull();
  });
});
