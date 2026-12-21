import { fromLocalDateAndTime } from '../lib/format';
import type { Quadrant } from '../lib/types';

export type Board = Exclude<Quadrant, 'inbox'>;

/** The core's default time of day for a due date. */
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

/** A horizontal swipe this long (px) on the board switches board. */
export const SWIPE_MIN_PX = 50;

/**
 * The board a swipe lands on: left goes to the next board, right to the previous one.
 * Mostly vertical moves (scrolling) and swipes past either end change nothing.
 */
export function swipeBoard(current: Board, dx: number, dy: number): Board | null {
  if (Math.abs(dx) < SWIPE_MIN_PX || Math.abs(dx) < 1.5 * Math.abs(dy)) return null;
  const i = BOARDS.findIndex((b) => b.key === current) + (dx < 0 ? 1 : -1);
  return BOARDS[i]?.key ?? null;
}
