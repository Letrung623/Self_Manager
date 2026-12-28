export function placeAfter(
  ids: string[],
  dragged: string,
  over: string,
  below: boolean
): string | null | undefined {
  const rest = ids.filter((id) => id !== dragged);
  const target = rest.indexOf(over);
  if (target < 0) return undefined;
  const at = below ? target + 1 : target;
  if (ids.indexOf(dragged) === at) return undefined;
  return at === 0 ? null : rest[at - 1];
}

export function placeStep(ids: string[], id: string, step: -1 | 1): string | null | undefined {
  const next = ids[ids.indexOf(id) + step];
  return next === undefined ? undefined : placeAfter(ids, id, next, step === 1);
}

export function isBelowMiddle(row: Element, y: number): boolean {
  const box = row.getBoundingClientRect();
  return y > box.top + box.height / 2;
}
