import { describe, expect, it } from 'vitest';
import { placeAt, placeStep } from '../lib/reorder';
import { swipeRoute } from '../mobile/route';

describe('Place of a dragged row', () => {
  const ids = ['a', 'b', 'c'];
  it('is the row above the slot, or null at the top', () => {
    expect(placeAt(ids, 'a', 1)).toBe('b');
    expect(placeAt(ids, 'a', 2)).toBe('c');
    expect(placeAt(ids, 'c', 0)).toBeNull();
    expect(placeAt(ids, 'c', 1)).toBe('a');
    expect(placeAt(ids, 'new', 3)).toBe('c');
  });
  it('is undefined when nothing changes', () => {
    expect(placeAt(ids, 'b', 1)).toBeUndefined();
    expect(placeStep(ids, 'a', -1)).toBeUndefined();
    expect(placeStep(ids, 'c', 1)).toBeUndefined();
  });
  it('moves one step with the keyboard', () => {
    expect(placeStep(ids, 'b', -1)).toBeNull();
    expect(placeStep(ids, 'b', 1)).toBe('c');
  });
});

describe('Swipe between the tabs', () => {
  it('goes to the neighbour and stops at both ends', () => {
    expect(swipeRoute({ tab: 'lich' }, -1)).toEqual({ tab: 'pomodoro' });
    expect(swipeRoute({ tab: 'pomodoro' }, -1)).toEqual({ tab: 'hom-nay' });
    expect(swipeRoute({ tab: 'hom-nay' }, -1)).toBeNull();
    expect(swipeRoute({ tab: 'lich' }, 1)).toEqual({ tab: 'ghi-chu' });
    expect(swipeRoute({ tab: 'ghi-chu' }, 1)).toEqual({ tab: 'them' });
    expect(swipeRoute({ tab: 'them' }, 1)).toBeNull();
    expect(swipeRoute({ tab: 'them', page: 'nhat-ky' }, -1)).toEqual({ tab: 'them' });
  });
});
