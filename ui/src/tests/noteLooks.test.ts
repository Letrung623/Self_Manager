import { describe, expect, it } from 'vitest';
import rust from '../../../crates/core/src/notes/looks.rs?raw';
import { NOTE_LOOKS, noteLook, noteStyle } from '../lib/noteLooks';

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}

describe('Note colours', () => {
  it.each(NOTE_LOOKS)('$name keeps every kind of text readable (WCAG AA)', (l) => {
    const marks = l.picture?.marks ?? [];
    const low: string[] = [];
    const check = (what: string, fronts: string[], backs: string[], least: number) => {
      for (const f of fronts)
        for (const b of backs) if (contrast(f, b) < least) low.push(`${what} ${f} on ${b}: ${contrast(f, b).toFixed(2)}`);
    };
    check('text', [l.ink, l.muted, l.danger], [l.paper, l.shade, l.strong, ...marks], 4.5);
    check('link', [l.link], [l.paper, l.shade, ...marks], 4.5);
    check('tick', [l.paper], [l.accent], 4.5);
    check('list dot', [l.accent], [l.paper, ...marks], 3);
    check('border', [l.line], [l.paper, ...marks], 3);
    expect(low).toEqual([]);
  });

  it('declares every colour its picture is drawn with', () => {
    for (const l of NOTE_LOOKS) {
      const drawn = decodeURIComponent(l.picture?.background ?? '').match(/#[0-9A-F]{6}/gi) ?? [];
      expect([...new Set(drawn)].sort()).toEqual([...(l.picture?.marks ?? [])].sort());
    }
  });

  it('loads nothing from the network', () => {
    for (const l of NOTE_LOOKS) {
      const urls = noteStyle(l.id).match(/url\("[^"]*"/g) ?? [];
      expect(urls.every((u) => u.startsWith('url("data:'))).toBe(true);
    }
  });

  it('has the same ids and widget colours as the core', () => {
    const rows = [...rust.matchAll(/look\("(\w+)", "(#\w+)", "(#\w+)", "(#\w+)", "(#\w+)"\)/g)].map((m) => m.slice(1));
    expect(rows).toEqual(NOTE_LOOKS.map((l) => [l.id, l.paper, l.ink, l.muted, l.line]));
  });

  it("draws the widget's pictures in the same colours", () => {
    const files = import.meta.glob<string>('../../../crates/app/gen/android/app/src/main/res/drawable/widget_note_*.xml', {
      query: '?raw',
      import: 'default',
      eager: true
    });
    for (const l of NOTE_LOOKS.filter((l) => l.picture && l.id !== 'grid')) {
      const xml = Object.entries(files).filter(([name]) => name.includes(`widget_note_${l.id}`)).map(([, text]) => text);
      const drawn = xml.join('').match(/#[0-9A-F]{6}/gi) ?? [];
      expect([...new Set(drawn)].sort()).toEqual([...l.picture!.marks].sort());
    }
  });

  it('shows no colour and an unknown one like the app itself', () => {
    for (const id of [null, undefined, '', 'aurora']) {
      expect(noteLook(id)).toBeNull();
      expect(noteStyle(id)).toBe('');
    }
  });
});
