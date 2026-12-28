import { cleanup, fireEvent, render, waitFor } from '@testing-library/svelte';
import { ensureSyntaxTree } from '@codemirror/language';
import { EditorState, type StateCommand } from '@codemirror/state';
import { afterEach, describe, expect, it, vi } from 'vitest';
import MissingNoteFiles from '../components/MissingNoteFiles.svelte';
import NotesPage from '../pages/NotesPage.svelte';
import { api, setApiTransport } from '../lib/api';
import {
  cycleHeading,
  liveMarks,
  noteLanguage,
  toggleBold,
  toggleList,
  toggleTask,
  toggleTaskAt
} from '../lib/noteEditor';
import { floatingNote } from '../lib/noteWindow';
import { closeConfirm, confirmState, toastState } from '../lib/uiState.svelte';
import type { NoteFolderStatus } from '../lib/types';
import { appError, fakeCore } from './fakeCore';

function stateOf(marked: string): EditorState {
  const anchor = marked.indexOf('|');
  const rest = marked.replace('|', '');
  const second = rest.indexOf('|');
  return EditorState.create({
    doc: rest.replace('|', ''),
    selection: { anchor, head: second < 0 ? anchor : second },
    extensions: noteLanguage
  });
}

function show(state: EditorState): string {
  const { from, to } = state.selection.main;
  const text = state.doc.toString();
  return from === to
    ? `${text.slice(0, from)}|${text.slice(from)}`
    : `${text.slice(0, from)}|${text.slice(from, to)}|${text.slice(to)}`;
}

function run(marked: string, ...commands: StateCommand[]): string {
  let state = stateOf(marked);
  for (const c of commands) c({ state, dispatch: (tr) => (state = tr.state) });
  return show(state);
}

describe('Note toolbar', () => {
  it('turns lines into tasks and back', () => {
    expect(run('mua |sữa', toggleTask)).toBe('- [ ] mua |sữa');
    expect(run('|', toggleTask)).toBe('- [ ] |');
    expect(run('- mua |sữa', toggleTask)).toBe('- [ ] mua |sữa');
    expect(run('mua |sữa', toggleTask, toggleTask)).toBe('mua |sữa');
    expect(run('|một\n\nhai|', toggleTask)).toBe('- [ ] |một\n\n- [ ] hai|');
  });
  it('turns lines into a list and back', () => {
    expect(run('a|', toggleList)).toBe('- a|');
    expect(run('- [x] a|', toggleList)).toBe('- a|');
    expect(run('a|', toggleList, toggleList)).toBe('a|');
  });
  it('steps through the heading levels', () => {
    expect(run('a|', cycleHeading)).toBe('# a|');
    expect(run('a|', cycleHeading, cycleHeading)).toBe('## a|');
    expect(run('a|', cycleHeading, cycleHeading, cycleHeading, cycleHeading)).toBe('a|');
  });
  it('makes a word or a selection bold and back', () => {
    expect(run('rất qu|an trọng', toggleBold)).toBe('rất **qu|an** trọng');
    expect(run('|rất| hay', toggleBold)).toBe('**|rất|** hay');
    expect(run('|rất| hay', toggleBold, toggleBold)).toBe('|rất| hay');
    expect(run('|**rất**| hay', toggleBold)).toBe('|rất| hay');
    expect(run('a |', toggleBold)).toBe('a **|**');
  });
  it('ticks only the box that was pressed', () => {
    const state = stateOf('|- [ ] a\n- [x] b');
    const after = (pos: number) => state.update(toggleTaskAt(state, pos)!).state.doc.toString();
    expect(after(0)).toBe('- [x] a\n- [x] b');
    expect(after(8)).toBe('- [ ] a\n- [ ] b');
  });
});

describe('Live markdown', () => {
  function hidden(marked: string, focused = true): string[] {
    const state = stateOf(marked);
    ensureSyntaxTree(state, state.doc.length, 5000);
    const out: string[] = [];
    liveMarks(state, [{ from: 0, to: state.doc.length }], focused).shown.between(0, state.doc.length, (from, to, d) => {
      if (d.spec.class === undefined) out.push(state.sliceDoc(from, to));
    });
    return out;
  }
  it('hides the marks except where the cursor is', () => {
    expect(hidden('# Mua\n\nrất **gấp** |')).toEqual(['# ', '**', '**']);
    expect(hidden('# Mu|a\n\nrất **gấp**')).toEqual(['**', '**']);
    expect(hidden('# Mua\n\nrất **gấ|p**')).toEqual(['# ']);
    expect(hidden('# Mu|a', false)).toEqual(['# ']);
  });
  it('always shows a box for a task', () => {
    expect(hidden('- [ ] a|\n- [x] b\n- c')).toEqual(['- [ ]', '- [x]', '-']);
  });
  it('shows a stored image instead of its link and leaves other links alone', () => {
    const link = `![](images/${'a'.repeat(32)}.jpg)`;
    expect(hidden(`${link}|`)).toEqual([link]);
    expect(hidden(`x ${link} y|`)).toEqual([link]);
    expect(hidden('![](https://a.vn/x.png)|')).toEqual([]);
    expect(hidden('![](images/abc.jpg)|')).toEqual([]);
  });
  it('does not take a dash under a line of text for a heading', () => {
    expect(hidden('chữ\n-|')).toEqual([]);
  });
});

describe('Notes page', () => {
  afterEach(() => {
    cleanup();
    closeConfirm();
    setApiTransport(null);
    vi.restoreAllMocks();
  });
  const byId = (id: string) => document.querySelector<HTMLElement>(`[data-id="${id}"]`);
  const text = () => [...byId('soan-ghi-chu')!.querySelectorAll('.cm-line')].map((l) => l.textContent).join('\n');

  function core(extra: Parameters<typeof fakeCore>[0] = {}) {
    const store: Record<string, { title: string; body: string; n: number }> = {
      n1: { title: 'Mua sắm', body: 'sữa', n: 1 }
    };
    const note = (id: string) => ({ id, title: store[id].title, body: store[id].body, version: `v${store[id].n}`, updated_at: 0 });
    let changed: (p: unknown) => void = () => {};
    vi.spyOn(api, 'onEvent').mockImplementation(async (name, cb) => {
      if (name === 'data_changed') changed = cb;
      return () => {};
    });
    const fake = fakeCore({
      'note.list': () => ({
        notes: Object.entries(store).map(([id, n]) => ({ id, title: n.title, snippet: n.body, updated_at: 0 }))
      }),
      'note.get': ({ id }) => {
        if (!store[id as string]) throw appError('NOT_FOUND', 'Không tìm thấy ghi chú này');
        return note(id as string);
      },
      'note.create': ({ title, body }) => {
        store.n2 = { title: title as string, body: body as string, n: 1 };
        return note('n2');
      },
      'note.save': ({ id, title, body }) => {
        const old = store[id as string];
        store[id as string] = { title: title as string, body: body as string, n: old.n + 1 };
        return { note: note(id as string), kept_other_copy: false };
      },
      'note.delete': ({ id }) => {
        delete store[id as string];
        return {};
      },
      ...extra
    });
    return { ...fake, store, fromOtherDevice: () => changed({ areas: ['notes'] }) };
  }

  async function type(title: string) {
    await fireEvent.input(byId('gc-ten')!, { target: { value: title } });
  }

  it('creates a note on the first words and saves later ones into it', async () => {
    const c = core();
    render(NotesPage);
    await fireEvent.click(byId('nut-them-ghi-chu')!);
    await waitFor(() => expect(byId('gc-ten')).toBeTruthy());
    await type('Ý tưởng');
    await waitFor(() => expect(c.inputsOf('note.create')).toEqual([{ title: 'Ý tưởng', body: '' }]), { timeout: 2000 });
    await fireEvent.click(byId('gc-o-tick')!);
    await waitFor(
      () => expect(c.inputsOf('note.save')).toEqual([{ id: 'n2', title: 'Ý tưởng', body: '- [ ] ', version: 'v1' }]),
      { timeout: 2000 }
    );
  });

  it('leaves nothing behind when an empty note is closed', async () => {
    const c = core();
    render(NotesPage);
    await fireEvent.click(byId('nut-them-ghi-chu')!);
    await waitFor(() => expect(byId('gc-ve')).toBeTruthy());
    await fireEvent.click(byId('gc-ve')!);
    await waitFor(() => expect(byId('soan-ghi-chu')).toBeNull());
    expect(c.inputsOf('note.create')).toEqual([]);
  });

  it('saves at once when another note is opened or the page closes', async () => {
    const c = core();
    render(NotesPage);
    await waitFor(() => expect(byId('gc-n1')).toBeTruthy());
    await fireEvent.click(byId('gc-n1')!);
    await waitFor(() => expect(text()).toBe('sữa'));
    await type('Đi chợ');
    await fireEvent.click(byId('nut-them-ghi-chu')!);
    await waitFor(() => expect((byId('gc-ten') as HTMLInputElement).value).toBe(''));
    expect(c.store.n1.title).toBe('Đi chợ');
    await type('Mới');
    await fireEvent.click(byId('gc-gach-dong')!);
    cleanup();
    await waitFor(() => expect(c.store.n2).toMatchObject({ title: 'Mới', body: '- ' }));
  });

  it('follows an edit and a delete made on another device', async () => {
    const c = core();
    render(NotesPage);
    await waitFor(() => expect(byId('gc-n1')).toBeTruthy());
    await fireEvent.click(byId('gc-n1')!);
    await waitFor(() => expect(text()).toBe('sữa'));
    c.store.n1 = { title: 'Mua sắm', body: 'sữa\ntrứng', n: 5 };
    c.fromOtherDevice();
    await waitFor(() => expect(text()).toBe('sữa\ntrứng'));
    expect(c.inputsOf('note.save')).toEqual([]);
    delete c.store.n1;
    c.fromOtherDevice();
    await waitFor(() => expect(byId('soan-ghi-chu')).toBeNull());
  });

  it('keeps an unsaved note open until the owner gives it up', async () => {
    core({
      'note.save': () => {
        throw appError('IO', 'Không lưu được');
      }
    });
    render(NotesPage);
    await waitFor(() => expect(byId('gc-n1')).toBeTruthy());
    await fireEvent.click(byId('gc-n1')!);
    await waitFor(() => expect(byId('gc-ten')).toBeTruthy());
    await type('Khác');
    await fireEvent.click(byId('gc-ve')!);
    await waitFor(() => expect(confirmState.open).toBe(true));
    expect(byId('soan-ghi-chu')).toBeTruthy();
    expect(byId('gc-trang-thai')!.textContent).toBe('Chưa lưu được');
  });

  it('puts a note on the home screen once it has text', async () => {
    const c = core({ 'note.pin': () => ({ added: false }) });
    render(NotesPage);
    await fireEvent.click(byId('nut-them-ghi-chu')!);
    await waitFor(() => expect(byId('gc-ten')).toBeTruthy());
    const pin = async () => {
      await fireEvent.click(byId('gc-cai-dat')!);
      await fireEvent.click(byId('gc-them-man-hinh')!);
    };
    await pin();
    await waitFor(() => expect(toastState.message).toBe('Ghi chú này còn trống'));
    await type('Đi chợ');
    await pin();
    await waitFor(() => expect(toastState.message).toBe('Không thêm được vào màn hình chính của máy này'));
    expect(c.inputsOf('note.pin')).toEqual([{ id: 'n2' }]);
    expect(byId('gc-menu-cai-dat')).toBeNull();
  });

  describe('folder on this computer', () => {
    const off: NoteFolderStatus = { path: null, problem: null, skipped: [], missing: [] };
    const VAULT = 'D:\\Vault';

    function folderCore(files: number, start = off) {
      let status = start;
      return core({
        'note.folder': () => status,
        'note.folderCheck': () => ({ files }),
        'note.folderSet': ({ path }) => (status = { ...off, path: path as string | null })
      });
    }

    async function choose() {
      vi.spyOn(api, 'pickFolder').mockResolvedValue(VAULT);
      await fireEvent.click(byId('gc-cai-dat-chung')!);
      await fireEvent.click(byId('gc-chon-thu-muc')!);
    }

    it('uses an empty folder at once, then stops on request', async () => {
      const c = folderCore(0);
      render(NotesPage);
      await choose();
      await waitFor(() => expect(byId('gc-thu-muc')!.textContent).toBe(`Thư mục: ${VAULT}`));
      expect(confirmState.open).toBe(false);
      await fireEvent.click(byId('gc-cai-dat-chung')!);
      await fireEvent.click(byId('gc-bo-thu-muc')!);
      await confirmState.onConfirm!();
      await waitFor(() => expect(byId('gc-thu-muc')).toBeNull());
      expect(c.inputsOf('note.folderSet')).toEqual([{ path: VAULT }, { path: null }]);
    });

    it('asks before taking in the notes a folder already has', async () => {
      const c = folderCore(12);
      render(NotesPage);
      await choose();
      await waitFor(() => expect(confirmState.open).toBe(true));
      expect(confirmState.body).toContain('12 file .md');
      expect(c.inputsOf('note.folderSet')).toEqual([]);
      await confirmState.onConfirm!();
      expect(c.inputsOf('note.folderSet')).toEqual([{ path: VAULT }]);
    });

    it('says when the folder cannot be opened', async () => {
      folderCore(0, { ...off, path: VAULT, problem: 'unavailable' });
      render(NotesPage);
      await waitFor(() => expect(byId('gc-loi-thu-muc')!.textContent).toContain('Không mở được thư mục'));
    });

    it('offers no folder on the phone', async () => {
      vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue('Mozilla/5.0 (Linux; Android 15)');
      const c = core();
      render(NotesPage);
      await waitFor(() => expect(byId('gc-n1')).toBeTruthy());
      expect(byId('gc-cai-dat-chung')).toBeNull();
      expect(c.inputsOf('note.folder')).toEqual([]);
    });

    it('asks once about files that are gone and keeps the notes on a no', async () => {
      const gone = { ...off, path: VAULT, missing: [{ id: 'n1', title: 'Mua sắm' }] };
      let changed: (p: unknown) => void = () => {};
      vi.spyOn(api, 'onEvent').mockImplementation(async (_, cb) => {
        changed = cb;
        return () => {};
      });
      const c = fakeCore({
        'note.folder': () => gone,
        'note.folderMissing': () => ({ ...off, path: VAULT })
      });
      const view = render(MissingNoteFiles, { hold: true });
      await waitFor(() => expect(c.inputsOf('note.folder').length).toBe(1));
      expect(confirmState.open).toBe(false);
      await view.rerender({ hold: false });
      await waitFor(() => expect(confirmState.open).toBe(true));
      expect(confirmState.body).toContain('“Mua sắm”');
      const { onCancel } = confirmState;
      closeConfirm();
      changed(gone);
      await new Promise((r) => setTimeout(r));
      expect(confirmState.open).toBe(false);
      await onCancel!();
      expect(c.inputsOf('note.folderMissing')).toEqual([{ ids: ['n1'], delete: false }]);

      changed(gone);
      await waitFor(() => expect(confirmState.open).toBe(true));
      await confirmState.onConfirm!();
      expect(c.inputsOf('note.folderMissing')[1]).toEqual({ ids: ['n1'], delete: true });
    });
  });

  describe('floating window', () => {
    const quiet = { 'note.unpin': () => ({}), 'note.setOnTop': () => ({}) };
    const float = (id: string) => render(NotesPage, { floating: { id, onTop: false } });

    it('shows one note alone, keeps it on top and saves before closing', async () => {
      const c = core(quiet);
      float('n1');
      await waitFor(() => expect(text()).toBe('sữa'));
      expect(byId('ds-ghi-chu')).toBeNull();
      expect(byId('gc-xoa')).toBeNull();
      await fireEvent.click(byId('gc-ghim')!);
      await waitFor(() => expect(byId('gc-ghim')!.ariaPressed ?? byId('gc-ghim')!.getAttribute('aria-pressed')).toBe('true'));
      expect(c.inputsOf('note.setOnTop')).toEqual([{ id: 'n1', on_top: true }]);
      await type('Khác');
      await fireEvent.click(byId('gc-dong')!);
      await waitFor(() => expect(c.inputsOf('note.unpin')).toEqual([{ id: 'n1' }]));
      expect(c.store.n1.title).toBe('Khác');
      expect(c.calls.findIndex((x) => x.name === 'note.save')).toBeLessThan(c.calls.findIndex((x) => x.name === 'note.unpin'));
    });

    it('goes away when its note is deleted', async () => {
      const c = core(quiet);
      float('n1');
      await waitFor(() => expect(text()).toBe('sữa'));
      delete c.store.n1;
      c.fromOtherDevice();
      await waitFor(() => expect(c.inputsOf('note.unpin')).toEqual([{ id: 'n1' }]));
      expect(floatingNote('?note=n1&top=1')).toEqual({ id: 'n1', onTop: true });
      expect(floatingNote('')).toBeNull();
    });
  });

  describe('images', () => {
    const ID = 'b'.repeat(32);
    const LINK = `![](images/${ID}.gif)`;
    const pictures = () => [...document.querySelectorAll<HTMLElement>('.nd-anh')];

    async function openNote(body: string, extra: Parameters<typeof fakeCore>[0] = {}) {
      const c = core({
        'note.imageAdd': () => ({ name: `${ID}.gif` }),
        'note.imageGet': () => ({ mime: 'image/gif', data: 'R0lG' }),
        ...extra
      });
      c.store.n1.body = body;
      render(NotesPage);
      await waitFor(() => expect(byId('gc-n1')).toBeTruthy());
      await fireEvent.click(byId('gc-n1')!);
      await waitFor(() => expect(byId('gc-noi-dung')).toBeTruthy());
      return c;
    }

    it('adds a picked image on its own line and saves the link', async () => {
      const c = await openNote('');
      const file = new File(['GIF'], 'a.gif', { type: 'image/gif' });
      await fireEvent.change(byId('gc-chon-anh')!, { target: { files: [file] } });
      await waitFor(() => expect(c.store.n1.body).toBe(`${LINK}\n`), { timeout: 2000 });
      expect(c.inputsOf('note.imageAdd')).toEqual([{ data: btoa('GIF') }]);
      await waitFor(() => expect(pictures()[0].querySelector('img')!.src).toBe('data:image/gif;base64,R0lG'));
    });

    it('fills in an image that arrives after its note', async () => {
      let here = false;
      const c = await openNote(LINK, {
        'note.imageGet': () => {
          if (!here) throw appError('NOT_FOUND', 'Ảnh này chưa có trên máy');
          return { mime: 'image/gif', data: 'R0lG' };
        }
      });
      await waitFor(() => expect(pictures()[0].textContent).toContain('chưa đồng bộ'));
      here = true;
      c.fromOtherDevice();
      await waitFor(() => expect(pictures()[0].querySelector('img')).toBeTruthy());
    });

    it('offers copy and save on a right click, and on a long press only after a second', async () => {
      const c = await openNote(LINK, { 'note.imageSave': () => ({ file_name: 'x.gif', place: 'thư mục Downloads' }) });
      await waitFor(() => expect(pictures()[0].querySelector('img')).toBeTruthy());
      await fireEvent.contextMenu(pictures()[0]);
      expect([...byId('gc-menu-anh')!.querySelectorAll('button')].map((b) => b.textContent)).toEqual(['Copy ảnh', 'Lưu ảnh']);
      await fireEvent.click(byId('gc-anh-luu')!);
      await waitFor(() => expect(c.inputsOf('note.imageSave')).toEqual([{ id: ID }]));
      expect(byId('gc-menu-anh')).toBeNull();

      const press = Object.assign(new Event('pointerdown', { bubbles: true }), { pointerType: 'touch', clientX: 5, clientY: 5 });
      pictures()[0].dispatchEvent(press);
      await fireEvent.contextMenu(pictures()[0]);
      expect(byId('gc-menu-anh')).toBeNull();
      await waitFor(() => expect(byId('gc-menu-anh')).toBeTruthy(), { timeout: 1500 });
    });
  });
});
