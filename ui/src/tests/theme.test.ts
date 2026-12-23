import { cleanup, fireEvent, render, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import Root from '../Root.svelte';
import ThemeStudio from '../components/ThemeStudio.svelte';
import { setApiTransport } from '../lib/api';
import choices from '../lib/themeChoices.json';
import { FONTS, areaIcon, defaultTheme, isResetShortcut, lookVars, paint, themeState } from '../lib/theme.svelte';
import { AREA_ICONS, ICONS } from '../lib/themeIcons';
import type { Look, Theme, ThemeState } from '../lib/types';
import { appError, fakeCore } from './fakeCore';

const byId = (id: string) => document.querySelector<HTMLElement>(`[data-id="${id}"]`);
const rootVar = (name: string) => document.documentElement.style.getPropertyValue(name);

const look = (change: (t: Theme) => void = () => {}, nen = '#112233'): Look => {
  const theme = defaultTheme('laptop');
  change(theme);
  return { theme, tokens: { '--nen': nen, '--ti-bo': '2', '--hoa-tiet': '#abcdef' } };
};

const noAi = { configured: false, usable_here: false, agent: null, agent_name: null, providers: [] };

function studioCore(over: Parameters<typeof fakeCore>[0] = {}, state: ThemeState = { look: null, versions: [] }) {
  return fakeCore({
    'theme.get': () => state,
    'theme.presets': () => ({ looks: [look((t) => (t.meta.name = 'Hacker'))] }),
    'theme.images': () => ({ images: [] }),
    'ai.status': () => noAi,
    'theme.apply': () => ({}),
    'theme.reset': () => ({ look: null, versions: [] }),
    'theme.check': (i) => ({ ...look(), theme: i.theme }),
    ...over
  });
}

beforeEach(() => {
  themeState.look = null;
  themeState.device = 'laptop';
});

afterEach(() => {
  cleanup();
  paint(null);
  setApiTransport(null);
});

describe('the lists shared with the core', () => {
  it('has a font, an icon and a default icon for every name', () => {
    expect(Object.keys(FONTS).sort()).toEqual(Object.keys(choices.fonts).sort());
    expect(Object.keys(ICONS).sort()).toEqual([...choices.icons].sort());
    expect(Object.keys(AREA_ICONS).sort()).toEqual([...choices.areas].sort());
    for (const svg of Object.values(ICONS)) expect(svg).toMatch(/^<(path|circle|rect|line|polyline|polygon|ellipse)/);
  });
});

describe('painting a look', () => {
  it('puts the values on the page and takes every one off again', () => {
    paint(look());
    expect(rootVar('--nen')).toBe('#112233');
    expect(rootVar('--nen-khung')).toBe('transparent');
    paint(null);
    expect(document.documentElement.getAttribute('style') ?? '').toBe('');
  });

  it('shows a sticker in its slot and nothing in the others', () => {
    const vars = lookVars(look((t) => (t.decorations = [{ slot: 'header', image: null, sticker: 'ribbon', size: 40, opacity: 0.5 }])));
    expect(vars['--tt-dau']).toContain('🎀');
    expect(vars['--tt-dau-co']).toBe('40px');
    expect(vars['--tt-phai']).toBe('none');
  });

  it('leaves out a picture that is not there', () => {
    const vars = lookVars(look((t) => (t.decorations = [{ slot: 'header', image: 'gone', sticker: null, size: 40, opacity: 1 }])));
    expect(vars['--tt-dau']).toBe('none');
  });

  it('keeps the app icons unless the theme brings a set', () => {
    expect(areaIcon(null, 'goals')).toBeNull();
    expect(areaIcon(look(), 'goals')).toBeNull();
    const l = look((t) => (t.icons = { set: 'lucide', areas: { goals: 'crown' } }));
    expect(areaIcon(l, 'goals')).toBe(ICONS.crown);
    expect(areaIcon(l, 'diary')).toBe(ICONS[AREA_ICONS.diary]);
  });
});

describe('going back to the default look', () => {
  it('knows Ctrl+Alt+0 from AltGr+0', () => {
    const key = (init: KeyboardEventInit) => new KeyboardEvent('keydown', { code: 'Digit0', ctrlKey: true, altKey: true, ...init });
    expect(isResetShortcut(key({}))).toBe(true);
    expect(isResetShortcut(key({ modifierAltGraph: true }))).toBe(false);
    expect(isResetShortcut(key({ altKey: false }))).toBe(false);
  });

  it('works from the keyboard on any page', async () => {
    const core = studioCore(
      { 'app.state': () => ({ today: '2026-12-23', weekday: 3, iso_week: 52, platform: 'windows' }) },
      { look: look(), versions: [] }
    );
    render(Root, { isDev: false });
    await waitFor(() => expect(rootVar('--nen')).toBe('#112233'));
    await fireEvent.keyDown(window, { code: 'Digit0', ctrlKey: true, altKey: true });
    await waitFor(() => expect(rootVar('--nen')).toBe(''));
    expect(core.inputsOf('theme.reset')).toEqual([{ device: 'laptop' }]);
  });
});

describe('the studio', () => {
  const open = async (id = 'cd-giao-dien-laptop') => {
    render(ThemeStudio);
    await fireEvent.click(byId(id)!);
    await waitFor(() => expect(byId('cd-gd-mau')).toBeTruthy());
  };

  it('previews a sample without touching the app, then applies it', async () => {
    const core = studioCore();
    await open();
    await fireEvent.click(byId('cd-gd-mau')!);
    await waitFor(() => expect(byId('cd-giao-dien-xem-truoc')).toBeTruthy());
    expect(rootVar('--nen')).toBe('');
    expect(core.inputsOf('theme.apply')).toEqual([]);
    await fireEvent.click(byId('cd-gd-ca-hai')!);
    await fireEvent.click(byId('cd-gd-ap-dung')!);
    await waitFor(() => expect(core.inputsOf('theme.apply').length).toBe(1));
    expect(core.inputsOf('theme.apply')[0].devices).toEqual(['laptop', 'phone']);
    await waitFor(() => expect(byId('cd-giao-dien-xem-truoc')).toBeNull());
  });

  it('cancels a draft without applying', async () => {
    const core = studioCore();
    await open();
    await fireEvent.click(byId('cd-gd-mau')!);
    await waitFor(() => expect(byId('cd-gd-huy')).toBeTruthy());
    await fireEvent.click(byId('cd-gd-huy')!);
    await waitFor(() => expect(byId('cd-giao-dien-xem-truoc')).toBeNull());
    expect(core.inputsOf('theme.apply')).toEqual([]);
  });

  it('works without an AI: says so and still lets every value be changed', async () => {
    const core = studioCore();
    await open('cd-giao-dien-phone');
    expect(byId('cd-gd-thiet-ke')).toBeNull();
    expect(byId('cd-gd-ai')!.textContent).toContain('Chưa có AI');
    await fireEvent.change(byId('cd-gd-mau-primary')!, { target: { value: '#ff0000' } });
    await waitFor(() => expect(core.inputsOf('theme.check').length).toBe(1));
    const sent = core.inputsOf('theme.check')[0] as { device: string; theme: Theme };
    expect(sent.device).toBe('phone');
    expect(sent.theme.colors.primary).toBe('#ff0000');
    await waitFor(() => expect(byId('cd-giao-dien-xem-truoc')).toBeTruthy());
  });

  it('asks the AI on this computer without a PIN and refines the draft', async () => {
    const core = studioCore({
      'ai.status': () => ({ ...noAi, agent: 'claude', agent_name: 'Claude Code' }),
      'theme.design': () => look((t) => (t.meta.name = 'Hồng'))
    });
    await open();
    expect(byId('cd-gd-pin')).toBeNull();
    await fireEvent.input(byId('cd-gd-mo-ta')!, { target: { value: 'hồng dễ thương' } });
    await fireEvent.click(byId('cd-gd-thiet-ke')!);
    await waitFor(() => expect(byId('cd-giao-dien-xem-truoc')).toBeTruthy());
    expect(core.inputsOf('theme.design')[0]).toEqual({ device: 'laptop', wish: 'hồng dễ thương', images: [] });
    await fireEvent.input(byId('cd-gd-mo-ta')!, { target: { value: 'đậm hơn' } });
    await fireEvent.click(byId('cd-gd-thiet-ke')!);
    await waitFor(() => expect(core.inputsOf('theme.design').length).toBe(2));
    expect((core.inputsOf('theme.design')[1].current as Theme).meta.name).toBe('Hồng');
  });

  it('needs the AI PIN for the saved key and keeps the look when the AI fails', async () => {
    const core = studioCore({
      'ai.status': () => ({ ...noAi, configured: true, usable_here: true }),
      'theme.design': () => {
        throw appError('AI_FAILED' as never, 'AI trả về giao diện không dùng được');
      }
    });
    await open();
    await fireEvent.input(byId('cd-gd-mo-ta')!, { target: { value: 'tối' } });
    await fireEvent.click(byId('cd-gd-thiet-ke')!);
    await waitFor(() => expect(byId('cd-gd-loi')!.textContent).toContain('PIN'));
    expect(core.inputsOf('theme.design')).toEqual([]);
    await fireEvent.input(byId('cd-gd-pin')!, { target: { value: '123456' } });
    await fireEvent.click(byId('cd-gd-thiet-ke')!);
    await waitFor(() => expect(byId('cd-gd-loi')!.textContent).toContain('không dùng được'));
    expect((byId('cd-gd-pin') as HTMLInputElement).value).toBe('');
    expect((byId('cd-gd-mo-ta') as HTMLTextAreaElement).value).toBe('tối');
    expect(core.inputsOf('theme.apply')).toEqual([]);
  });

  it('refuses an SVG before it reaches the core', async () => {
    const core = studioCore();
    await open();
    const file = new File(['<svg/>'], 'x.svg', { type: 'image/svg+xml' });
    await fireEvent.change(byId('cd-gd-them-anh')!, { target: { files: [file] } });
    await waitFor(() => expect(byId('cd-gd-loi')!.textContent).toContain('PNG'));
    expect(core.inputsOf('theme.imageAdd')).toEqual([]);
  });

  it('resets from the button without opening a device', async () => {
    const core = studioCore();
    render(ThemeStudio);
    await fireEvent.click(byId('cd-giao-dien-khoi-phuc')!);
    await waitFor(() => expect(core.inputsOf('theme.reset')).toEqual([{ device: 'laptop' }]));
  });
});
