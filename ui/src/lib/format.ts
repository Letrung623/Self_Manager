import type { Quadrant, SyncLogEntry, SyncStatus } from './types';

export const WEEKDAY_NAMES = [
  'Thứ 2',
  'Thứ 3',
  'Thứ 4',
  'Thứ 5',
  'Thứ 6',
  'Thứ 7',
  'Chủ Nhật'
];

export const HEADER_WEEKDAYS = [
  'Thứ Hai',
  'Thứ Ba',
  'Thứ Tư',
  'Thứ Năm',
  'Thứ Sáu',
  'Thứ Bảy',
  'Chủ Nhật'
];

export function weekdayLabel(wd: number | null): string {
  if (!wd || wd < 1 || wd > 7) return '—';
  return WEEKDAY_NAMES[wd - 1];
}

export function formatHeaderDate(dateStr: string, weekday: number): string {
  const [y, m, d] = dateStr.split('-');
  const wname = HEADER_WEEKDAYS[(weekday - 1 + 7) % 7] || '';
  return `${wname}, ${d}/${m}/${y}`;
}

export function formatDdMmYyyy(dateStr: string): string {
  const [y, m, d] = dateStr.split('-');
  return `${d}/${m}/${y}`;
}

export function formatDueShort(utcMs: number): string {
  const dt = new Date(utcMs);
  const d = String(dt.getDate()).padStart(2, '0');
  const m = String(dt.getMonth() + 1).padStart(2, '0');
  const hh = String(dt.getHours()).padStart(2, '0');
  const mm = String(dt.getMinutes()).padStart(2, '0');
  return `${d}/${m} ${hh}:${mm}`;
}

export function toLocalInputDate(utcMs: number | null): string {
  if (utcMs === null) return '';
  const dt = new Date(utcMs);
  const y = dt.getFullYear();
  const m = String(dt.getMonth() + 1).padStart(2, '0');
  const d = String(dt.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

export function toLocalInputTime(utcMs: number | null): string {
  if (utcMs === null) return '';
  const dt = new Date(utcMs);
  const hh = String(dt.getHours()).padStart(2, '0');
  const mm = String(dt.getMinutes()).padStart(2, '0');
  return `${hh}:${mm}`;
}

export function fromLocalDateAndTime(dateStr: string, timeStr: string): number | null {
  if (!dateStr) return null;
  const t = timeStr || '23:59';
  const [y, m, d] = dateStr.split('-').map(Number);
  const [hh, mm] = t.split(':').map(Number);
  if (!y || !m || !d || Number.isNaN(hh) || Number.isNaN(mm)) return null;
  const dt = new Date(y, m - 1, d, hh, mm, 0, 0);
  return dt.getTime();
}

export function formatTimeLeftChip(dueAt: number, nowMs: number): string | null {
  const diff = dueAt - nowMs;
  if (diff <= 0) return null;
  const hours = Math.floor(diff / 3600_000);
  if (hours < 24) {
    return `còn ${Math.max(1, hours)} giờ`;
  }
  const days = Math.floor(diff / (24 * 3600_000));
  return `còn ${days} ngày`;
}

export function quadrantLabel(q: Quadrant | null): string {
  switch (q) {
    case 'deadline':
      return 'Deadline';
    case 'important':
      return 'Quan trọng';
    case 'minor':
      return 'Không quan trọng lắm';
    case 'delegated':
      return 'Nhờ người khác';
    case 'inbox':
      return 'Nhập nhanh';
    default:
      return '';
  }
}

export function formatSyncedAt(utcMs: number | null, nowMs: number): string {
  if (utcMs === null) return 'chưa có';
  return toLocalInputDate(utcMs) === toLocalInputDate(nowMs)
    ? formatHhMmUtc(utcMs)
    : formatDueShort(utcMs);
}

export function formatRecoveryCode(raw: string): string {
  const clean = raw.toUpperCase().replace(/[^A-Z0-9]/g, '').slice(0, 16);
  return clean.match(/.{1,4}/g)?.join('-') ?? '';
}

export function syncProblemText(problem: SyncStatus['problem']): string {
  switch (problem) {
    case 'no_network':
      return 'Máy này chưa có mạng nội bộ. Hãy kết nối Wi-Fi.';
    case 'peer_unreachable':
      return 'Hai máy phải chung Wi-Fi và cùng mở app. Nếu đã đủ cả hai mà vẫn không nối được, router có thể đang chặn các máy thấy nhau: hãy tắt “AP isolation” (hoặc “mạng khách”) trong cài đặt router.';
    case 'version_mismatch':
      return 'Hãy cập nhật app trên máy kia.';
    case 'clock_skew':
      return 'Đồng hồ hai máy lệch nhau quá 1 giờ. Hãy chỉnh lại giờ rồi đồng bộ sẽ tự chạy tiếp.';
    case 'permission_needed':
      return 'Điện thoại đang chặn app dùng mạng nội bộ. Bấm “Đồng bộ ngay” rồi chọn Cho phép. Nếu không thấy hỏi, hãy bật quyền “Thiết bị ở gần” cho Self Manager trong cài đặt điện thoại.';
    case 'not_paired':
      return 'Máy kia đã gỡ ghép đôi với máy này. Hãy bấm Gỡ ở đây rồi quét lại mã QR.';
    case 'bad_data':
      return 'Hai máy không đọc được dữ liệu của nhau. Hãy cập nhật app trên cả hai máy lên bản mới nhất.';
    default:
      return '';
  }
}

export function syncLogText(entry: SyncLogEntry): string {
  switch (entry.kind) {
    case 'connected':
      return 'Đã kết nối và đồng bộ';
    case 'received':
      return 'Đã nhận dữ liệu mới';
    case 'disconnected':
      return 'Mất kết nối';
    case 'problem': {
      const [problem, detail] = (entry.reason ?? '').split(/:(.*)/s);
      if (detail === 'silent') return 'Máy kia ngừng trả lời';
      const text = syncProblemText(problem as SyncStatus['problem']) || 'Có lỗi khi đồng bộ';
      return detail ? `${text} (${detail})` : text;
    }
  }
}

export function formatMinutesText(totalMin: number): string {
  const h = Math.floor(totalMin / 60);
  const m = totalMin % 60;
  if (m === 0) return `${h}g`;
  return `${h}g ${m}p`;
}

export function formatMmSs(ms: number): string {
  const totalSec = Math.max(0, Math.ceil(ms / 1000));
  const m = Math.floor(totalSec / 60);
  const s = totalSec % 60;
  return `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

export function formatHhMmUtc(utcMs: number): string {
  const dt = new Date(utcMs);
  return `${String(dt.getHours()).padStart(2, '0')}:${String(dt.getMinutes()).padStart(2, '0')}`;
}
