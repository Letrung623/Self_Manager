import { api } from './api';
import { askConfirm } from './uiState.svelte';

/** Asks when the app opened empty although a copy of its data exists. Returns whether it asked. */
export async function offerLostData(onDeclined: () => void): Promise<boolean> {
  const copy = await api.copiesOffer();
  if (!copy) return false;
  const when = new Date(copy.saved_at).toLocaleString('vi-VN', {
    day: '2-digit',
    month: '2-digit',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit'
  });
  askConfirm({
    title: 'Tìm thấy dữ liệu cũ của bạn',
    body: `App đang trống, nhưng máy còn bản sao lúc ${when}: ${copy.tasks} việc · ${copy.events} lịch · ${copy.diary_pages} trang nhật ký. Bạn muốn khôi phục không?`,
    confirmLabel: 'Khôi phục',
    danger: false,
    onConfirm: () => api.copiesRestore(copy.name),
    onCancel: onDeclined
  });
  return true;
}
