import { tick } from 'svelte';
import { cubicOut } from 'svelte/easing';
import { prefersReducedMotion } from 'svelte/motion';
import type { TransitionConfig } from 'svelte/transition';

/** The same steps as `--nhanh`, `--vua` and `--em` in base.css. */
export const FAST_MS = 120;
export const NORMAL_MS = 200;
const EASE = 'cubic-bezier(0.2, 0.8, 0.2, 1)';

/** A longer list changes at once: moving every row would make a slow phone stutter. */
const ROWS_MAX = 40;

export const still = () => prefersReducedMotion.current;

/** For a list moved by the user's own drag: it slides even where animations are turned off, or the gap would just jump. */
export const dragMs = (rows: number) => (rows > ROWS_MAX ? 0 : NORMAL_MS);

export const rowMs = (rows: number) => (still() || rows > ROWS_MAX ? 0 : NORMAL_MS);

const shift = (ms: number, css: (t: number, u: number) => string): TransitionConfig => ({
  duration: still() ? 0 : ms,
  easing: cubicOut,
  css
});

export const fadeOut = (_: Element) => shift(FAST_MS, (t) => `opacity: ${t}`);

export const toastMove = (_: Element) => shift(NORMAL_MS, (t, u) => `opacity: ${t}; translate: 0 ${u * 16}px`);

const filled = new WeakSet<Element>();

/** The rows a list opens with come with their page; only later ones make an entrance. */
export function rowIn(node: Element, rows: number): TransitionConfig {
  const list = node.parentElement;
  const opening = list !== null && !filled.has(list);
  if (opening) queueMicrotask(() => filled.add(list));
  return {
    ...shift(NORMAL_MS, (t, u) => `opacity: ${t}; translate: 0 ${u * -8}px`),
    duration: opening ? 0 : rowMs(rows)
  };
}

export const rowOut = (_: Element, rows: number): TransitionConfig => ({
  ...shift(FAST_MS, (t, u) => `opacity: ${t}; translate: ${u * 16}px 0`),
  duration: rowMs(rows) && FAST_MS
});

type Landing = { to: (node: HTMLElement) => { x: number; y: number } | null; always?: boolean };

/** Carries what was lifted into the place it was dropped in. `to` is asked once the page has settled. */
export const glideTo = (node: HTMLElement, { to, always = false }: Landing) => () => {
  const from = node.getBoundingClientRect();
  const end = to(node);
  const dx = end ? end.x - from.left - from.width / 2 : 0;
  const dy = end ? end.y - from.top - from.height / 2 : 0;
  const glide = shift(NORMAL_MS, (t, u) => `opacity: ${Math.min(1, t * 2)}; translate: ${u * dx}px ${u * dy}px`);
  return always ? { ...glide, duration: NORMAL_MS } : glide;
};

/** Moves the mark behind the chosen item (its `::after`) over from the item chosen before. */
export function slideChosen(node: HTMLElement, options: { key: unknown; chosen: string }) {
  const find = () => node.querySelector<HTMLElement>(options.chosen);
  let last = find();
  let { key } = options;
  return {
    async update(next: { key: unknown; chosen: string }) {
      if (next.key === key) return;
      key = next.key;
      await tick();
      const now = find();
      const before = last?.isConnected ? last.getBoundingClientRect() : null;
      last = now;
      if (!now || !before || still()) return;
      const after = now.getBoundingClientRect();
      if (!after.width || !before.width) return;
      const from = `${before.left - after.left}px ${before.top - after.top}px`;
      now.animate([{ translate: from }, { translate: '0 0' }], {
        duration: NORMAL_MS,
        easing: EASE,
        pseudoElement: '::after'
      });
    }
  };
}

/** Lets a finished task be seen as finished before it leaves the list. */
export const seen = () => new Promise<void>((done) => setTimeout(done, still() ? 0 : 280));

export function reveal(elements: Iterable<Element>) {
  if (still()) return;
  for (const el of elements) {
    el.animate([{ opacity: 0, translate: '0 -6px' }, { opacity: 1, translate: '0 0' }], { duration: NORMAL_MS, easing: EASE });
  }
}
