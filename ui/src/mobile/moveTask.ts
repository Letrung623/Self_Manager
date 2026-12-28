import { fromLocalDateAndTime } from '../lib/format';
import type { Quadrant } from '../lib/types';

export type Board = Exclude<Quadrant, 'inbox'>;

export const DEFAULT_DUE_TIME = '21:00';

export type MoveCheck = { ok: true; dueAt: number | undefined } | { ok: false; error: string };

export function needsDue(target: Board): boolean {
  return target === 'important' || target === 'minor';
}

/**
 * Checks the move sheet the way the core does: Quan trọng and Không quan trọng lắm need a
 * due date in the future (the task's own one counts). The 3-day push to Deadline stays in the core.
 */
export function checkMove(
  target: Board,
  date: string,
  time: string,
  currentDue: number | null,
  nowMs: number
): MoveCheck {
  const dueAt = date ? fromLocalDateAndTime(date, time || DEFAULT_DUE_TIME) : null;
  if (date && dueAt === null) return { ok: false, error: 'Ngày hoặc giờ không hợp lệ' };
  if (needsDue(target)) {
    const effective = dueAt ?? currentDue;
    if (effective === null) return { ok: false, error: 'Ô này bắt buộc có hạn chót' };
    if (effective <= nowMs) return { ok: false, error: 'Hạn chót phải ở tương lai' };
  }
  return { ok: true, dueAt: dueAt ?? undefined };
}

export const BOARDS: { key: Board; label: string; short: string; color: string; light: string }[] = [
  { key: 'deadline', label: 'Deadline', short: 'Deadline', color: 'var(--do)', light: 'var(--do-nhat)' },
  { key: 'important', label: 'Quan trọng', short: 'Quan trọng', color: 'var(--cam)', light: 'var(--cam-nhat)' },
  { key: 'minor', label: 'Không quan trọng lắm', short: 'Không QT', color: 'var(--lam)', light: 'var(--lam-nhat)' },
  { key: 'delegated', label: 'Nhờ người khác', short: 'Nhờ người', color: 'var(--xam)', light: 'var(--xam-nhat)' }
];

export const BOARD_IDS: Record<Board, string> = {
  deadline: 'deadline',
  important: 'quan-trong',
  minor: 'khong-qt',
  delegated: 'nho'
};

export const SWIPE_MIN_PX = 50;

export function swipeStep(dx: number, dy: number): -1 | 0 | 1 {
  if (Math.abs(dx) < SWIPE_MIN_PX || Math.abs(dx) < 1.5 * Math.abs(dy)) return 0;
  return dx < 0 ? 1 : -1;
}

export function swipeBoard(current: Board, dx: number, dy: number): Board | null {
  const step = swipeStep(dx, dy);
  if (step === 0) return null;
  return BOARDS[BOARDS.findIndex((b) => b.key === current) + step]?.key ?? null;
}
