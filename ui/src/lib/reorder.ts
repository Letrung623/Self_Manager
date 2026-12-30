/**
 * What a row dropped in `slot` stands after: null for the first place, undefined when it is there already.
 */
export function placeAt(ids: string[], id: string, slot: number): string | null | undefined {
  if (ids[slot] === id) return undefined;
  return ids.filter((other) => other !== id)[slot - 1] ?? null;
}

export function placeStep(ids: string[], id: string, step: -1 | 1): string | null | undefined {
  const slot = ids.indexOf(id) + step;
  return ids[slot] === undefined ? undefined : placeAt(ids, id, slot);
}

/** How long a finger rests on a task before it can be dragged. Below Android's own long press (500 ms). */
export const HOLD_MS = 400;
export const HOLD_SLOP_PX = 8;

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
