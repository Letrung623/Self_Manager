import { fromLocalDateAndTime } from '../lib/format';
import type { Quadrant } from '../lib/types';

export type Board = Exclude<Quadrant, 'inbox'>;

export const DEFAULT_DUE_TIME = '21:00';

export type MoveCheck = { ok: true; dueAt: number | undefined } | { ok: false; error: string };

export function needsDue(target: Board): boolean {
  return target === 'important' || target === 'minor';
}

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

export const BOARDS: { key: Board; id: string; label: string; short: string; color: string; light: string }[] = [
  { key: 'deadline', id: 'deadline', label: 'Deadline', short: 'Deadline', color: 'var(--do)', light: 'var(--do-nhat)' },
  { key: 'important', id: 'quan-trong', label: 'Quan trọng', short: 'Quan trọng', color: 'var(--cam)', light: 'var(--cam-nhat)' },
  { key: 'minor', id: 'khong-qt', label: 'Không quan trọng lắm', short: 'Không QT', color: 'var(--lam)', light: 'var(--lam-nhat)' },
  { key: 'delegated', id: 'nho', label: 'Nhờ người khác', short: 'Nhờ người', color: 'var(--xam)', light: 'var(--xam-nhat)' }
];

export function boardBeside(board: Board, step: -1 | 1): Board | undefined {
  return BOARDS[BOARDS.findIndex((b) => b.key === board) + step]?.key;
}

const SWIPE_MIN_PX = 50;

export function swipeStep(dx: number, dy: number): -1 | 0 | 1 {
  if (Math.abs(dx) < SWIPE_MIN_PX || Math.abs(dx) < 1.5 * Math.abs(dy)) return 0;
  return dx < 0 ? 1 : -1;
}

export function swipeBoard(current: Board, dx: number, dy: number): Board | null {
  const step = swipeStep(dx, dy);
  return (step && boardBeside(current, step)) || null;
}

/** The click that ends a swipe or a drag must not also press what is under it. A touch that moved may
 * fire no click at all, so this is a short window rather than a flag. */
export function clickSwallower() {
  let until = 0;
  return {
    swallowNextClick: () => (until = performance.now() + 400),
    onClickCapture(e: MouseEvent) {
      if (performance.now() > until) return;
      e.stopPropagation();
      e.preventDefault();
    }
  };
}

const THREE_DAYS_MS = 72 * 3600 * 1000;

export function dropAsksDue(target: Board, currentDue: number | null, nowMs: number): boolean {
  return needsDue(target) && (currentDue === null || currentDue - nowMs <= THREE_DAYS_MS);
}

export const FLIP_FIRST_MS = 250;
export const FLIP_AGAIN_MS = 700;
export type Place = { board: Board; slot: number };

const FLIP_ZONE = 0.2;
const FLIP_MOVED_PX = 24;

export function edgeStep(x: number, startX: number, box: { left: number; right: number }): -1 | 0 | 1 {
  const zone = (box.right - box.left) * FLIP_ZONE;
  if (x < box.left + zone && startX - x >= FLIP_MOVED_PX) return -1;
  if (x > box.right - zone && x - startX >= FLIP_MOVED_PX) return 1;
  return 0;
}
