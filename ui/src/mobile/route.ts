import type { ThemeArea } from '../lib/types';

export type MorePage = 'muc-tieu' | 'lo-trinh' | 'nhat-ky' | 'cai-dat';

export type MobileRoute =
  | { tab: 'hom-nay' | 'pomodoro' | 'lich' }
  | { tab: 'them'; page?: MorePage };

export type MobileTab = MobileRoute['tab'];

export const TABS: { tab: MobileTab; label: string; area: ThemeArea; icon: string }[] = [
  {
    tab: 'hom-nay',
    label: 'Actually Output',
    area: 'actually-output',
    icon: '<rect x="4" y="4" width="16" height="16" rx="4"/><path d="m8.5 12 2.5 2.5 4.5-5"/>'
  },
  {
    tab: 'pomodoro',
    label: 'Pomodoro',
    area: 'pomodoro',
    icon: '<circle cx="12" cy="13" r="8"/><path d="M12 9v4l2.5 2M9.5 2.5h5"/>'
  },
  {
    tab: 'lich',
    label: 'Lịch',
    area: 'timetable',
    icon: '<rect x="3.5" y="5" width="17" height="15" rx="3"/><path d="M3.5 10h17M8 3v4M16 3v4"/>'
  },
  {
    tab: 'them',
    label: 'Thêm',
    area: 'more',
    icon: '<circle cx="6" cy="12" r="1.3"/><circle cx="12" cy="12" r="1.3"/><circle cx="18" cy="12" r="1.3"/>'
  }
];

export const MORE_PAGES: { page: MorePage; label: string; area: ThemeArea; icon: string; tint: string }[] = [
  { page: 'muc-tieu', label: 'Mục tiêu', area: 'goals', icon: '◎', tint: 'var(--nhan-nhat)' },
  { page: 'lo-trinh', label: 'Lộ trình dài hạn', area: 'roadmap', icon: '🧭', tint: 'var(--cam-nhat)' },
  { page: 'nhat-ky', label: 'Nhật ký', area: 'diary', icon: '✎', tint: 'var(--chinh-nhat)' },
  { page: 'cai-dat', label: 'Cài đặt', area: 'settings', icon: '⚙', tint: 'var(--mat2)' }
];

export function isDiary(route: MobileRoute): boolean {
  return route.tab === 'them' && route.page === 'nhat-ky';
}
