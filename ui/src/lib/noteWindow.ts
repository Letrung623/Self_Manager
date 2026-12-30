import { getCurrentWindow } from '@tauri-apps/api/window';

export type FloatingNote = { id: string; onTop: boolean };

export function floatingNote(search: string): FloatingNote | null {
  const params = new URLSearchParams(search);
  const id = params.get('note');
  return id ? { id, onTop: params.get('top') === '1' } : null;
}

export async function setWindowTitle(title: string) {
  await getCurrentWindow().setTitle(title);
}

const DRAG_AFTER_PX = 4;

/** For a text box on the bar that moves the window: a press that moves drags the window, one that does not edits. */
export function dragsWindow(box: HTMLInputElement) {
  let from: { x: number; y: number } | null = null;
  const onDown = (e: MouseEvent) => {
    if (e.button !== 0 || document.activeElement === box) return;
    e.preventDefault();
    from = { x: e.clientX, y: e.clientY };
  };
  const onMove = (e: MouseEvent) => {
    if (!from || Math.hypot(e.clientX - from.x, e.clientY - from.y) < DRAG_AFTER_PX) return;
    from = null;
    getCurrentWindow().startDragging().catch(() => {});
  };
  const onUp = () => {
    if (from) box.focus();
    from = null;
  };
  const onLeave = () => box.blur();
  box.addEventListener('mousedown', onDown);
  window.addEventListener('mousemove', onMove);
  window.addEventListener('mouseup', onUp);
  window.addEventListener('blur', onLeave);
  return {
    destroy() {
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
      window.removeEventListener('blur', onLeave);
    }
  };
}
