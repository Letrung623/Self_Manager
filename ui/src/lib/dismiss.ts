import { askConfirm } from './uiState.svelte';

export function dismissOutside(backdrop: HTMLElement, close: () => void) {
  let pressed = false;
  backdrop.addEventListener('pointerdown', (e) => (pressed = e.target === backdrop));
  backdrop.addEventListener('click', (e) => {
    if (pressed && e.target === backdrop) close();
    pressed = false;
  });
}

export function askDiscard(body: string, onConfirm: () => Promise<void> | void) {
  askConfirm({ title: 'Bỏ thay đổi?', body, confirmLabel: 'Bỏ thay đổi', onConfirm });
}

export function closeOrAsk(dirty: boolean, close: () => void) {
  if (dirty) askDiscard('Nội dung vừa sửa chưa được lưu.', close);
  else close();
}
