import { cleanup, fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, expect, it, vi } from 'vitest';
import { rowIn, rowMs, slideChosen } from '../lib/motion';
import ConfirmDialog from '../components/ConfirmDialog.svelte';
import { askConfirm } from '../lib/uiState.svelte';

afterEach(() => {
  cleanup();
  document.body.innerHTML = '';
  vi.restoreAllMocks();
});

it('changes a long list at once', () => {
  expect(rowMs(5)).toBeGreaterThan(0);
  expect(rowMs(200)).toBe(0);
});

it('brings in only the rows added after a list has opened', async () => {
  document.body.innerHTML = '<ul><li></li><li></li></ul>';
  const [a, b] = document.querySelectorAll('li');
  expect([rowIn(a, 2).duration, rowIn(b, 2).duration]).toEqual([0, 0]);
  await Promise.resolve();
  const c = a.parentElement!.appendChild(document.createElement('li'));
  expect(rowIn(c, 3).duration).toBeGreaterThan(0);
});

it('moves the mark from the old choice to the new one, and only when the choice changes', async () => {
  document.body.innerHTML = '<nav><b class="on">1</b><b>2</b></nav>';
  const [one, two] = document.querySelectorAll('b');
  const at = (el: Element, top: number) => vi.spyOn(el, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, top, 50, 20));
  at(one, 0);
  at(two, 40);
  const animate = vi.spyOn(two, 'animate');
  const mark = slideChosen(document.querySelector('nav')!, { key: 'a', chosen: '.on' });
  await mark.update({ key: 'a', chosen: '.on' });
  expect(animate).not.toHaveBeenCalled();
  one.className = '';
  two.className = 'on';
  await mark.update({ key: 'b', chosen: '.on' });
  expect(animate.mock.calls[0][0]).toEqual([{ translate: '0px -40px' }, { translate: '0 0' }]);
});

it('takes a closed dialog away and can open it again', async () => {
  render(ConfirmDialog);
  for (let i = 0; i < 2; i++) {
    askConfirm({ title: 'Bỏ?', body: '', onConfirm: () => {} });
    await waitFor(() => expect(document.querySelector('[role=dialog]')).toBeTruthy());
    await fireEvent.click(document.querySelector('.nut-phu')!);
    await waitFor(() => expect(document.querySelector('[role=dialog]')).toBeNull());
  }
});
