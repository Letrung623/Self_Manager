import { askConfirm } from './uiState.svelte';

export function dismissOutside(backdrop: HTMLElement, close: () => void) {
  let pressed = false;
  const down = (e: Event) => (pressed = e.target === backdrop);
  const click = (e: Event) => {
    if (pressed && e.target === backdrop) close();
    pressed = false;
  };
  backdrop.addEventListener('pointerdown', down);
  backdrop.addEventListener('click', click);
  return {
    destroy() {
      backdrop.removeEventListener('pointerdown', down);
      backdrop.removeEventListener('click', click);
    }
  };
}

export function closeOrAsk(dirty: boolean, close: () => void) {
  if (!dirty) {
    close();
    return;
  }
  askConfirm({
    title: 'Bỏ thay đổi?',
    body: 'Nội dung vừa sửa chưa được lưu.',
    confirmLabel: 'Bỏ thay đổi',
    onConfirm: close
  });
}
