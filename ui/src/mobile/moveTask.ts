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

/** The core sends a task due this soon to Deadline, whichever board was asked for. */
const THREE_DAYS_MS = 72 * 3600 * 1000;

/** A drop asks for a due date only when the task has none that keeps it in the board it landed on. */
export function dropAsksDue(target: Board, currentDue: number | null, nowMs: number): boolean {
  return needsDue(target) && (currentDue === null || currentDue - nowMs <= THREE_DAYS_MS);
}

/** How long a finger rests on a task before it can be dragged. Below Android's own long press (500 ms). */
export const HOLD_MS = 400;
export const HOLD_SLOP_PX = 8;
export const FLIP_FIRST_MS = 250;
export const FLIP_AGAIN_MS = 700;
/** Where a dragged task will land: a board and a place among its other tasks. */
export type Place = { board: Board; slot: number };

/** The list of a board with the dragged task in the place it will land, which is the gap on screen. */
export function withDragged<T extends { id: string }>(tasks: T[], dragged: T, slot: number | null): T[] {
  const rest = tasks.filter((t) => t.id !== dragged.id);
  return slot === null ? rest : [...rest.slice(0, slot), dragged, ...rest.slice(slot)];
}

/**
 * The place a finger points at, `y` px down the list. `others` are the heights of the other rows and
 * `own` that of the dragged one. The place it has now holds for as long as the finger is inside it,
 * so rows of different heights cannot make the order swing back and forth.
 */
export function slotAt(y: number, others: number[], own: number, space: number, now: number | null): number {
  let top = 0;
  let best = 0;
  let nearest = Infinity;
  for (let slot = 0; slot <= others.length; slot++) {
    if (slot === now && y >= top && y <= top + own) return slot;
    const away = Math.abs(y - (top + own / 2));
    if (away < nearest) [best, nearest] = [slot, away];
    top += others[slot] + space;
  }
  return best;
}

const FLIP_ZONE = 0.2;
const FLIP_MOVED_PX = 24;

/** The board a drag asks for: held near the left or right side of the open one, after moving that way. */
export function edgeStep(x: number, startX: number, box: { left: number; right: number }): -1 | 0 | 1 {
  const zone = (box.right - box.left) * FLIP_ZONE;
  if (x < box.left + zone && startX - x >= FLIP_MOVED_PX) return -1;
  if (x > box.right - zone && x - startX >= FLIP_MOVED_PX) return 1;
  return 0;
}

const SCROLL_ZONE_PX = 90;
const SCROLL_MAX_PX_S = 900;

/** Pixels per second to scroll while a drag is held near the top (negative) or bottom of the list. */
export function edgeScroll(y: number, box: { top: number; bottom: number }): number {
  const speed = (depth: number) => Math.min(1, Math.max(0.15, depth / SCROLL_ZONE_PX)) * SCROLL_MAX_PX_S;
  const above = box.top + SCROLL_ZONE_PX - y;
  if (above > 0) return -speed(above);
  const below = y - (box.bottom - SCROLL_ZONE_PX);
  return below > 0 ? speed(below) : 0;
}
