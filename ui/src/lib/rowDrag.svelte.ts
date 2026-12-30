import { dragMs, rowMs } from './motion';
import { HOLD_MS, HOLD_SLOP_PX, edgeScroll, slotAt, withDragged } from './reorder';

export type Spot = { list: string; slot: number };

type Options<T> = {
  accepts?: (list: string, from: string) => boolean;
  /** The row stays in its new place until this settles, so it never jumps back while being saved. */
  drop: (item: T, at: Spot, from: string) => Promise<void>;
};
type Row<T> = { item: T; from: string };

const MOUSE_SLOP_PX = 4;
/** How far outside a list the pointer may stray, so the space between two boards does not send a row home. */
const STRAY_PX = 24;
/** The click that ends a drag comes with the release of the button. */
const CLICK_MS = 100;

const inside = (box: DOMRect, x: number, y: number, by = 0) =>
  x >= box.left - by && x <= box.right + by && y >= box.top - by && y <= box.bottom + by;

/**
 * Drags rows inside and between the lists of a desktop page. A mouse drags at once; a finger rests first,
 * and in the narrow layout it scrolls instead, where buttons do the same job.
 *
 * Markup: `use:root` on the page, `data-drop="<list>"` on each target with a `data-rows` element in it,
 * and `use:row` plus `data-row="<id>"` on each row. Lists are shown through `rows()`, with the dragged row
 * itself as the gap.
 */
export class RowDrag<T extends { id: string }> {
  item = $state.raw<T | null>(null);
  phase = $state<'idle' | 'moving' | 'placed'>('idle');
  at = $state.raw<Spot | null>(null);
  x = $state(0);
  y = $state(0);
  /** A copy of the lifted row, and where in it the pointer took hold. */
  card: HTMLElement | null = null;
  size = { width: 0, height: 0 };
  grip = { x: 0, y: 0 };

  #options: Options<T>;
  #root: HTMLElement | null = null;
  #from = '';
  #press: (Row<T> & { node: HTMLElement; x: number; y: number; pointer: number; timer?: ReturnType<typeof setTimeout> }) | null = null;
  #pointer = -1;
  #frame = 0;
  #lastFrame = 0;
  #lastScroll = 0;
  #releasedAt = -Infinity;
  #endedAt = -Infinity;
  #missed: (() => void) | null = null;

  constructor(options: Options<T>) {
    this.#options = options;
  }

  rows(list: string, items: T[]): T[] {
    const { item, at } = this;
    if (!item || !at) return items;
    if (at.list === list) return withDragged(items, item, at.slot);
    return items.some((i) => i.id === item.id) ? withDragged(items, item, null) : items;
  }

  over = (list: string) => this.phase === 'moving' && this.at?.list === list;
  lifted = (id: string) => this.phase === 'moving' && this.item?.id === id;

  slideMs = (rows: number) =>
    this.phase !== 'idle' || performance.now() - this.#endedAt < CLICK_MS ? dragMs(rows) : rowMs(rows);

  /** True while a row is held: a list that changes under it would move the gap. `again` runs once it is let go. */
  holdsBack(again: () => void): boolean {
    if (this.phase !== 'moving') return false;
    this.#missed = again;
    return true;
  }

  root = (node: HTMLElement) => {
    this.#root = node;
    const listeners: [string, (e: never) => void, boolean?][] = [
      ['pointermove', this.#onMove],
      ['pointerup', this.#onUp],
      ['pointercancel', this.#onCancel],
      ['click', this.#onClick, true],
      ['contextmenu', this.#onMenu]
    ];
    for (const [name, run, capture] of listeners) node.addEventListener(name, run as EventListener, capture);
    window.addEventListener('keydown', this.#onKey, true);
    return {
      destroy: () => {
        window.removeEventListener('keydown', this.#onKey, true);
        this.#dropPress();
        cancelAnimationFrame(this.#frame);
      }
    };
  };

  row = (node: HTMLElement, row: Row<T>) => {
    node.addEventListener('pointerdown', (e) => this.#onDown(e, node, row));
    // On the row and never removed: a touch goes on reporting to the element it began on, even one no longer in the page.
    node.addEventListener('touchmove', (e) => this.phase === 'moving' && e.cancelable && e.preventDefault(), { passive: false });
    return { update: (next: Row<T>) => void (row = next) };
  };

  /** Where the lifted card glides to: the row in the list it was dropped in, or the one it came from. */
  landing = (card: HTMLElement): { x: number; y: number } | null => {
    const find = (within: string) => this.#root?.querySelector<HTMLElement>(`${within}[data-row="${card.dataset.of}"]`);
    const row = find(`[data-drop="${this.at?.list ?? this.#from}"] `) ?? find('');
    if (!row) return null;
    const list = row.closest('[data-rows]');
    const box = list ? this.#layoutBox(row, list) : row.getBoundingClientRect();
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  };

  /** Where the row is laid out, not where it is drawn: it may still be sliding. */
  #layoutBox(row: HTMLElement, list: Element): DOMRect {
    const box = list.getBoundingClientRect();
    return new DOMRect(box.left + row.offsetLeft, box.top + row.offsetTop, row.offsetWidth, row.offsetHeight);
  }

  #onDown(e: PointerEvent, node: HTMLElement, row: Row<T>) {
    if (e.button !== 0 || this.phase !== 'idle') return;
    this.#dropPress();
    const touch = e.pointerType === 'touch';
    if (touch && window.matchMedia('(max-width: 900px)').matches) return;
    const timer = touch ? setTimeout(this.#pickUp, HOLD_MS) : undefined;
    this.#press = { ...row, node, x: e.clientX, y: e.clientY, pointer: e.pointerId, timer };
  }

  #dropPress() {
    clearTimeout(this.#press?.timer);
    this.#press = null;
  }

  #pickUp = () => {
    const press = this.#press;
    if (!press || !this.#root) return;
    this.#press = null;
    try {
      // On the page, not the row: changing list removes the row's own element.
      this.#root.setPointerCapture(press.pointer);
    } catch {
      // The pointer is already gone: nothing to capture.
    }
    const box = press.node.getBoundingClientRect();
    this.card = press.node.cloneNode(true) as HTMLElement;
    for (const el of [this.card, ...this.card.querySelectorAll('*')]) {
      for (const name of ['id', 'data-id', 'data-row', 'aria-describedby']) el.removeAttribute(name);
    }
    this.size = { width: box.width, height: box.height };
    this.grip = { x: press.x - box.left, y: press.y - box.top };
    // The boards keep their height, so the ones below stay put when a row leaves.
    for (const target of this.#targets()) target.style.minHeight = `${target.offsetHeight}px`;
    this.#root.style.cursor = 'grabbing';
    this.#pointer = press.pointer;
    this.#from = press.from;
    [this.x, this.y] = [press.x, press.y];
    this.at = null;
    this.item = press.item;
    this.phase = 'moving';
    this.#lastFrame = 0;
    this.#frame = requestAnimationFrame(this.#whileHeld);
  };

  #targets = () => [...(this.#root?.querySelectorAll<HTMLElement>('[data-drop]') ?? [])];

  #onMove = (e: PointerEvent) => {
    const press = this.#press;
    if (press && e.pointerId === press.pointer) {
      const moved = Math.hypot(e.clientX - press.x, e.clientY - press.y);
      if (press.timer) {
        if (moved >= HOLD_SLOP_PX) this.#dropPress();
      } else if (!(e.buttons & 1)) {
        this.#dropPress();
      } else if (moved >= MOUSE_SLOP_PX) {
        this.#pickUp();
      }
    }
    if (this.phase !== 'moving' || e.pointerId !== this.#pointer) return;
    [this.x, this.y] = [e.clientX, e.clientY];
    this.#aim();
  };

  #aim() {
    const { accepts = () => true } = this.#options;
    const targets = this.#targets().filter((t) => accepts(t.dataset.drop!, this.#from));
    const target =
      targets.find((t) => inside(t.getBoundingClientRect(), this.x, this.y)) ??
      targets.find((t) => t.dataset.drop === this.at?.list && inside(t.getBoundingClientRect(), this.x, this.y, STRAY_PX));
    const next = target ? { list: target.dataset.drop!, slot: this.#slotIn(target) } : null;
    if (next?.list !== this.at?.list || next?.slot !== this.at?.slot) this.at = next;
  }

  /** The gap nearest to the middle of the card in hand. */
  #slotIn(target: HTMLElement): number {
    const list = target.querySelector<HTMLElement>('[data-rows]');
    if (!list) return 0;
    const rows = [...list.querySelectorAll<HTMLElement>('[data-row]')];
    const now = rows.findIndex((r) => r.dataset.row === this.item?.id);
    const others = rows.filter((_, i) => i !== now).map((r) => r.offsetHeight);
    const y = this.y - this.grip.y + this.size.height / 2 - list.getBoundingClientRect().top;
    const space = parseFloat(getComputedStyle(list).rowGap) || 0;
    return slotAt(y, others, rows[now]?.offsetHeight ?? this.size.height, space, now < 0 ? null : now);
  }

  /** Runs every frame of a drag, because a pointer resting at an edge sends no events. */
  #whileHeld = (now: number) => {
    if (this.phase !== 'moving') return;
    this.#frame = requestAnimationFrame(this.#whileHeld);
    const seconds = this.#lastFrame ? Math.min(now - this.#lastFrame, 50) / 1000 : 0;
    this.#lastFrame = now;
    const own = this.#root?.closest('.cuon');
    const scroller = own ?? document.scrollingElement;
    if (!scroller) return;
    const view = own?.getBoundingClientRect() ?? { top: 0, bottom: window.innerHeight };
    scroller.scrollTop += edgeScroll(this.y, view) * seconds;
    if (scroller.scrollTop !== this.#lastScroll) this.#aim();
    this.#lastScroll = scroller.scrollTop;
  };

  #onUp = async (e: PointerEvent) => {
    if (e.pointerId === this.#press?.pointer) this.#dropPress();
    if (this.phase !== 'moving' || e.pointerId !== this.#pointer) return;
    this.#releasedAt = performance.now();
    const { item, at } = this;
    if (item && at) {
      this.phase = 'placed';
      this.#release();
      try {
        await this.#options.drop(item, at, this.#from);
      } finally {
        this.#end();
      }
      return;
    }
    this.#end();
  };

  #onCancel = (e: PointerEvent) => {
    if (e.pointerId === this.#press?.pointer) this.#dropPress();
    if (this.phase === 'moving' && e.pointerId === this.#pointer) this.#end();
  };

  #onKey = (e: KeyboardEvent) => {
    if (e.key !== 'Escape' || this.phase !== 'moving') return;
    e.stopPropagation();
    this.#end();
  };

  #onClick = (e: MouseEvent) => {
    if (performance.now() - this.#releasedAt > CLICK_MS) return;
    e.stopPropagation();
    e.preventDefault();
  };

  #onMenu = (e: MouseEvent) => {
    if (this.#press?.timer || this.phase === 'moving') e.preventDefault();
  };

  #release() {
    cancelAnimationFrame(this.#frame);
    if (this.#root) this.#root.style.cursor = '';
    for (const target of this.#targets()) target.style.minHeight = '';
  }

  #end() {
    this.#release();
    this.#endedAt = performance.now();
    this.phase = 'idle';
    this.item = null;
    this.at = null;
    const missed = this.#missed;
    this.#missed = null;
    missed?.();
  }
}
