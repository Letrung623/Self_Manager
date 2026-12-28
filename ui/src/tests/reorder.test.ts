import { describe, expect, it } from 'vitest';
import { placeAfter, placeStep } from '../lib/reorder';
import { swipeRoute } from '../mobile/route';

describe('Place of a dragged row', () => {
  const ids = ['a', 'b', 'c'];
  it('follows the half of the row it is dropped on', () => {
    expect(placeAfter(ids, 'a', 'b', true)).toBe('b');
    expect(placeAfter(ids, 'a', 'c', false)).toBe('b');
    expect(placeAfter(ids, 'c', 'a', false)).toBeNull();
    expect(placeAfter(ids, 'c', 'a', true)).toBe('a');
  });
  it('is undefined when nothing changes', () => {
    expect(placeAfter(ids, 'a', 'b', false)).toBeUndefined();
    expect(placeAfter(ids, 'b', 'a', true)).toBeUndefined();
    expect(placeAfter(ids, 'b', 'b', true)).toBeUndefined();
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
