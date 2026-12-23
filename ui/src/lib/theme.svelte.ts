import { api } from './api';
import choices from './themeChoices.json';
import { AREA_ICONS, ICONS } from './themeIcons';
import type { Look, Theme, ThemeArea, ThemeDevice, ThemeSlot, ThemeState } from './types';

const FALLBACK = '"Segoe UI", system-ui, sans-serif';
export const FONTS: Record<string, { label: string; css: string }> = {
  'be-vietnam-pro': { label: 'Be Vietnam Pro (gốc)', css: `"Be Vietnam Pro", ${FALLBACK}` },
  nunito: { label: 'Nunito (tròn, thân thiện)', css: `"Nunito Variable", ${FALLBACK}` },
  quicksand: { label: 'Quicksand (nhẹ, thoáng)', css: `"Quicksand Variable", ${FALLBACK}` },
  'baloo-2': { label: 'Baloo 2 (mập, dễ thương)', css: `"Baloo 2 Variable", ${FALLBACK}` },
  lora: { label: 'Lora (có chân, như sách)', css: '"Lora Variable", Georgia, serif' },
  'jetbrains-mono': { label: 'JetBrains Mono (kiểu hacker)', css: '"JetBrains Mono Variable", Consolas, monospace' }
};

export const STICKERS: Record<string, string> = choices.stickers;

/** The app's own look as a theme: where changing things by hand starts. */
export function defaultTheme(device: ThemeDevice): Theme {
  return {
    meta: { name: 'Của tôi', device, schema: 1 },
    colors: {
      background: '#FFFBF2',
      surface: '#FFFFFF',
      primary: '#0EA593',
      accent: '#DDF24A',
      text: '#1C2B2D',
      text_muted: '#66716F',
      danger: '#E5483D',
      success: '#18A558'
    },
    background: { kind: 'color', gradient_to: '#D7F5EF', image: null, overlay: 0.7, pattern: 'none' },
    typography: { font: 'be-vietnam-pro', base_size: 15, heading_weight: 800 },
    shape: { radius: 14, border_width: 1.5, border_style: 'solid', shadow: 'soft' },
    icons: { set: 'classic', areas: {} },
    decorations: [],
    effects: { sparkle: false, cursor_blink: false, level: 'none' }
  };
}

export const themeState = $state<{ device: ThemeDevice; look: Look | null }>({ device: 'laptop', look: null });

/** Picture id -> data URL; '' once a picture turned out to be missing. */
export const pictures = $state<Record<string, string>>({});
const asked = new Set<string>();

export async function loadPicture(id: string) {
  if (asked.has(id)) return;
  asked.add(id);
  try {
    pictures[id] = (await api.themeImageData(id)).url;
  } catch {
    // It may still arrive from the other device, so the next look asks again.
    asked.delete(id);
    pictures[id] = '';
  }
}

export function loadPictures(look: Look | null) {
  if (!look) return;
  const { background, decorations } = look.theme;
  const ids = [background.kind === 'image' ? background.image : null, ...decorations.map((d) => d.image)];
  ids.forEach((id) => id && void loadPicture(id));
}

const SLOT_VAR: Record<ThemeSlot, string> = {
  top_left: '--tt-trai',
  top_right: '--tt-phai',
  header: '--tt-dau',
  bottom_right: '--tt-duoi',
  empty_state: '--tt-rong'
};

const url = (data: string) => `url("${data}")`;

/** Everything CSS needs for a look. Goes on the page's root or on a preview box. */
export function lookVars(look: Look): Record<string, string> {
  const { theme, tokens } = look;
  const vars: Record<string, string> = {
    ...tokens,
    '--bo': `calc(14px * ${tokens['--ti-bo'] ?? 1})`,
    '--bo-nho': `calc(9px * ${tokens['--ti-bo'] ?? 1})`,
    '--font': (FONTS[theme.typography.font] ?? FONTS['be-vietnam-pro']).css,
    '--nen-khung': 'transparent',
    // Muted text straight on a picture would be hard to read.
    '--phu-tren-nen': theme.background.kind === 'image' ? 'var(--chu)' : 'var(--chu-phu)',
    '--con-tro': theme.effects.cursor_blink && theme.effects.level !== 'none' ? '"▋" / ""' : 'none'
  };
  for (const [slot, name] of Object.entries(SLOT_VAR)) {
    const d = theme.decorations.find((x) => x.slot === slot);
    const picture = d?.image ? pictures[d.image] : '';
    const sticker = d?.sticker ? STICKERS[d.sticker] : undefined;
    const shown = d && (picture || sticker);
    vars[name] = !shown ? 'none' : sticker ? `"${sticker}" / ""` : '"" / ""';
    vars[`${name}-anh`] = shown && picture ? url(picture) : 'none';
    vars[`${name}-co`] = shown ? `${d.size}px` : '0px';
    vars[`${name}-mo`] = String(d?.opacity ?? 1);
  }
  return vars;
}

export function styleText(vars: Record<string, string>): string {
  return Object.entries(vars)
    .map(([k, v]) => `${k}:${v}`)
    .join(';');
}

let applied: string[] = [];

/** Puts a look on the page, or takes the last one off. */
export function paint(look: Look | null) {
  const root = document.documentElement.style;
  const vars = look ? lookVars(look) : {};
  applied.filter((k) => !(k in vars)).forEach((k) => root.removeProperty(k));
  Object.entries(vars).forEach(([k, v]) => root.setProperty(k, v));
  applied = Object.keys(vars);
}

/** The icon of an area under a look, or null where the app keeps its own. */
export function areaIcon(look: Look | null, area: ThemeArea): string | null {
  if (look?.theme.icons.set !== 'lucide') return null;
  return ICONS[look.theme.icons.areas[area] ?? ''] ?? ICONS[AREA_ICONS[area]] ?? null;
}

export function showTheme(state: ThemeState) {
  // Every data change asks again; an unchanged look must not repaint the page.
  if (JSON.stringify(state.look) !== JSON.stringify(themeState.look)) themeState.look = state.look;
  loadPictures(state.look);
}

export async function loadTheme() {
  try {
    showTheme(await api.themeGet(themeState.device));
  } catch {
    // The look on screen stays; the shell reports a core that does not answer.
  }
}

export async function resetTheme() {
  showTheme(await api.themeReset(themeState.device));
}

/** Ctrl+Alt+0 works even when a theme makes the page unreadable. AltGr+0 types a character. */
export function isResetShortcut(e: KeyboardEvent): boolean {
  return e.ctrlKey && e.altKey && !e.shiftKey && e.code === 'Digit0' && !e.getModifierState('AltGraph');
}
