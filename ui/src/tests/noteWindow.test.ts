import { fireEvent } from '@testing-library/svelte';
import { afterEach, expect, it, vi } from 'vitest';
import { dragsWindow } from '../lib/noteWindow';

const startDragging = vi.hoisted(() => vi.fn(() => Promise.resolve()));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ startDragging }) }));

afterEach(() => {
  document.body.replaceChildren();
  startDragging.mockClear();
});

it('drags the window by its title, and edits the title on a plain click', async () => {
  const box = document.body.appendChild(document.createElement('input'));
  const action = dragsWindow(box);

  await fireEvent.mouseDown(box, { button: 0, clientX: 10, clientY: 10 });
  await fireEvent.mouseMove(window, { clientX: 12, clientY: 10 });
  expect(startDragging).not.toHaveBeenCalled();
  await fireEvent.mouseMove(window, { clientX: 20, clientY: 10 });
  await fireEvent.mouseMove(window, { clientX: 30, clientY: 10 });
  await fireEvent.mouseUp(window);
  expect(startDragging).toHaveBeenCalledTimes(1);
  expect(document.activeElement).not.toBe(box);

  await fireEvent.mouseDown(box, { button: 0, clientX: 10, clientY: 10 });
  await fireEvent.mouseUp(window);
  expect(document.activeElement).toBe(box);

  await fireEvent.mouseDown(box, { button: 0, clientX: 10, clientY: 10 });
  await fireEvent.mouseMove(window, { clientX: 40, clientY: 10 });
  expect(startDragging).toHaveBeenCalledTimes(1);
  action.destroy();
});
