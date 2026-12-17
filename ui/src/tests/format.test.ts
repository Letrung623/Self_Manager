import { describe, expect, it } from 'vitest';
import {
  formatRecoveryCode,
  formatSyncedAt,
  formatTimeLeftChip,
  fromLocalDateAndTime,
  toLocalInputDate,
  toLocalInputTime
} from '../lib/format';

describe('formatRecoveryCode', () => {
  it('accepts any spacing and case', () => {
    expect(formatRecoveryCode(' abcd efgh-jkmn pqrs ')).toBe('ABCD-EFGH-JKMN-PQRS');
    expect(formatRecoveryCode('ab')).toBe('AB');
    expect(formatRecoveryCode('')).toBe('');
  });
});

describe('dates', () => {
  it('round-trips a local date and time', () => {
    const ms = fromLocalDateAndTime('2026-12-22', '21:00')!;
    expect(toLocalInputDate(ms)).toBe('2026-12-22');
    expect(toLocalInputTime(ms)).toBe('21:00');
  });

  it('shows hours under one day and whole days above', () => {
    const now = 1_800_000_000_000;
    expect(formatTimeLeftChip(now + 23 * 3_600_000, now)).toBe('còn 23 giờ');
    expect(formatTimeLeftChip(now + 49 * 3_600_000, now)).toBe('còn 2 ngày');
    expect(formatTimeLeftChip(now - 1, now)).toBeNull();
  });

  it('shortens the last sync time of today', () => {
    const now = new Date(2026, 11, 17, 15, 0).getTime();
    expect(formatSyncedAt(new Date(2026, 11, 17, 13, 20).getTime(), now)).toBe('13:20');
    expect(formatSyncedAt(new Date(2026, 11, 12, 20, 5).getTime(), now)).toBe('12/12 20:05');
    expect(formatSyncedAt(null, now)).toBe('chưa có');
  });
});
