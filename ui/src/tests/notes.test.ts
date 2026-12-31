import { cleanup, fireEvent, getByRole, render, waitFor } from '@testing-library/svelte';
import { ensureSyntaxTree, foldedRanges, foldEffect } from '@codemirror/language';
import { EditorState, type StateCommand } from '@codemirror/state';
import { afterEach, describe, expect, it, vi } from 'vitest';
import MissingNoteFiles from '../components/MissingNoteFiles.svelte';
import NotesPage from '../pages/NotesPage.svelte';
import { api, setApiTransport } from '../lib/api';
import {
  cycleHeading,
  createNoteEditor,
  liveMarks,
  noteLanguage,
  openCodeBlock,
  toggleBold,
  toggleCode,
  toggleList,
  toggleTask,
  toggleTaskAt
} from '../lib/noteEditor';
import { NOTE_LOOKS } from '../lib/noteLooks';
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
  it('wraps lines in a code block and takes it apart again', () => {
    expect(run('|', toggleCode)).toBe('```\n|\n```\n');
    expect(run('a\nlet x|\nb', toggleCode)).toBe('a\n```\nlet x|\n```\nb');
    expect(run('a\n|x\ny|\nb', toggleCode, toggleCode)).toBe('a\nx\ny|\nb');
    expect(run('```js\nx|', toggleCode)).toBe('x|');
  });
  it('takes quote marks around a selection for the edges of the code', () => {
    expect(run(`|'''\nprint("Hello work")\n"""|`, toggleCode)).toBe('```\nprint("Hello work")|\n```\n');
  });
  it('keeps a fence inside the code from closing it', () => {
    expect(run('|a\n```\nx\n```|', toggleCode)).toBe('````\na\n```\nx\n```|\n````\n');
    expect(run('|```\nx\n```|', toggleCode)).toBe('|x|');
  });
  it('opens a closed code block on Enter after a fence', () => {
    const typed = (marked: string) => {
      const state = stateOf(marked);
      let next: EditorState | null = null;
      const took = openCodeBlock({ state, dispatch: (tr) => (next = tr.state) });
      return took ? show(next!) : null;
    };
    expect(typed('```|')).toBe('```\n|\n```\n');
    expect(typed("'''|\nsau")).toBe('```\n|\n```\nsau');
    expect(typed('```python|\n\n```\ncũ\n```')).toBe('```python\n|\n```\n\n```\ncũ\n```');
    expect(typed('```|\nx\n```')).toBeNull();
    expect(typed('```\nx\n```|')).toBeNull();
    expect(typed('```\n"""|\n```')).toBeNull();
    expect(typed("nói '''|")).toBeNull();
  });
  it('leaves the block when its closing line is typed by hand, but not for a docstring', () => {
    const enter = (marked: string) => {
      const state = stateOf(marked);
      let next: EditorState | null = null;
      return openCodeBlock({ state, dispatch: (tr) => (next = tr.state) }) ? show(next!) : null;
    };
    expect(enter('```\ncode\n```|\n```\nafter')).toBe('```\ncode\n```\n|after');
    expect(enter("```\ncode\n'''|\n```")).toBe('```\ncode\n```\n|');
    expect(enter('```\na\n```|\n```\nb\n```')).toBeNull();
    expect(enter('```\n"""\ndoc\n"""|\n```')).toBeNull();
    expect(enter('```\ndef f():\n    """|\n```')).toBeNull();
  });
  it('turns pasted quote marks into one code block from either end', () => {
    const enter = (marked: string) => {
      const state = stateOf(marked);
      let next: EditorState | null = null;
      return openCodeBlock({ state, dispatch: (tr) => (next = tr.state) }) ? show(next!) : null;
    };
    expect(enter(`'''\nprint("Hello work")\n"""|\nsau`)).toBe('```\nprint("Hello work")\n```\n|\nsau');
    expect(enter(`'''|\nprint(1)\n'''\nsau`)).toBe('```\n|\nprint(1)\n```\nsau');
  });
  it('wraps whole blocks and only the lines that are selected', () => {
    expect(run('|a\n```\nx|\n```\nsau', toggleCode)).toBe('````\na\n```\nx\n```|\n````\nsau');
    expect(run('|a\n|b', toggleCode)).toBe('```\na|\n```\nb');
    expect(run('- ```js\n  x|\n  ```', toggleCode)).toBe('-   x|');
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
  it('hides the fences of a code block unless the cursor is in it', () => {
    expect(hidden('```\n# x\n```\n|')).toEqual(['```', '```']);
    expect(hidden('```\n# |x\n```\n')).toEqual([]);
  });
  it('does not take a dash under a line of text for a heading', () => {
    expect(hidden('chữ\n-|')).toEqual([]);
  });
});

describe('Folding by heading', () => {
  const DOC = '# A\na1\n## A1\na2\n\n# B\nb1\n\n# C';
  let editor: ReturnType<typeof createNoteEditor>;
  let edits: string[];
  function open(doc = DOC) {
    edits = [];
    editor = createNoteEditor({
      parent: document.body,
      title: '',
      doc,
      onEdit: (t) => edits.push(t),
      onTitle: () => {},
      onHistory: () => {},
      onImages: () => {},
      onHiddenPaste: () => {}
    });
  }
  afterEach(() => editor.view.destroy());
  const buttons = () => [...editor.view.dom.querySelectorAll<HTMLElement>('.nd-gap')];
  const names = () => buttons().map((b) => b.getAttribute('aria-label'));
  const folds = () => {
    const out: string[] = [];
    foldedRanges(editor.view.state).between(0, editor.view.state.doc.length, (from, to) => {
      out.push(editor.view.state.sliceDoc(from, to));
    });
    return out;
  };

  it('hides a section with its smaller headings, up to the next heading of its level, and shows it again', () => {
    open();
    expect(names()).toEqual(['Thu gọn mục', 'Thu gọn mục', 'Thu gọn mục']);
    buttons()[0].click();
    expect(folds()).toEqual(['\na1\n## A1\na2']);
    expect(names()).toEqual(['Mở rộng mục', 'Thu gọn mục']);
    expect(editor.view.contentDOM.textContent).not.toContain('a1');
    buttons()[0].click();
    expect(folds()).toEqual([]);
    expect(edits).toEqual([]);
  });

  it('keeps the same button and box when they change, so the change can be drawn', () => {
    open('- [ ] a\n# B\nb');
    const box = editor.view.dom.querySelector<HTMLInputElement>('.nd-o')!;
    box.click();
    expect(editor.view.dom.querySelector('.nd-o')).toBe(box);
    expect([box.checked, edits.at(-1)]).toEqual([true, '- [x] a\n# B\nb']);
    const arrow = buttons()[0];
    arrow.click();
    expect(buttons()[0]).toBe(arrow);
    expect(arrow.getAttribute('aria-expanded')).toBe('false');
  });

  it('moves the cursor out of what it hides', () => {
    open();
    editor.view.dispatch({ selection: { anchor: 6 } });
    buttons()[0].click();
    expect(editor.view.state.selection.main.head).toBe(3);
    expect(folds()).toHaveLength(1);
  });

  it('stays folded while other text changes and opens when its own section or heading does', () => {
    open();
    buttons()[0].click();
    editor.view.dispatch({ changes: { from: 0, insert: 'đầu\n' } });
    editor.view.dispatch({ changes: { from: editor.view.state.doc.length, insert: ' cuối' } });
    expect(folds()).toHaveLength(1);
    editor.replace('', editor.view.state.doc.toString().replace('a2', 'a2\nmới'));
    expect(folds()).toEqual([]);
    buttons()[0].click();
    expect(folds()).toHaveLength(1);
    const at = editor.view.state.doc.toString().indexOf('# A');
    editor.view.dispatch({ changes: { from: at, to: at + 2 } });
    expect(folds()).toEqual([]);
  });

  it('opens when Enter splits a folded heading', () => {
    open();
    buttons()[0].click();
    editor.view.dispatch({ changes: { from: 3, insert: '\n' }, selection: { anchor: 4 } });
    expect(folds()).toEqual([]);
  });

  it('opens a fold without a heading in a note too long to parse at once', () => {
    open(`# A\n${'chữ dài\n'.repeat(60000)}# B\nb`);
    editor.view.dispatch({ effects: foldEffect.of({ from: 3, to: 4000 }) });
    editor.view.dispatch({ changes: { from: 0, to: 2 } });
    expect(folds()).toEqual([]);
  });

  it('does not take a comment in code for a heading', () => {
    open('```\n# x\ny\n```');
    expect(buttons()).toEqual([]);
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
    const store: Record<string, { title: string; body: string; n: number; color?: string }> = {
      n1: { title: 'Mua sắm', body: 'sữa', n: 1 }
    };
    const note = (id: string) => ({ id, title: store[id].title, body: store[id].body, version: `v${store[id].n}`, updated_at: 0, color: store[id].color ?? null });
    let changed: (p: unknown) => void = () => {};
    vi.spyOn(api, 'onEvent').mockImplementation(async (name, cb) => {
      if (name === 'data_changed') changed = cb;
      return () => {};
    });
    const fake = fakeCore({
      'note.list': () => ({
        notes: Object.entries(store).map(([id, n]) => ({ id, title: n.title, snippet: n.body, updated_at: 0, color: n.color ?? null }))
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
        store[id as string] = { ...old, title: title as string, body: body as string, n: old.n + 1 };
        return { note: note(id as string), kept_other_copy: false };
      },
      'note.setColor': ({ id, color }) => {
        store[id as string].color = (color as string | null) ?? undefined;
        return note(id as string);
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

  describe('undo and redo', () => {
    const key = (target: Element, k: string, code: number, shiftKey = false) =>
      fireEvent.keyDown(target, { key: k, keyCode: code, ctrlKey: true, shiftKey });
    const titleValue = () => (byId('gc-ten') as HTMLInputElement).value;
    const off = (id: string) => byId(id)!.getAttribute('aria-disabled') === 'true';
    const content = () => byId('gc-noi-dung')!;
    async function openNote(id: string, body: string) {
      await waitFor(() => expect(byId(`gc-${id}`)).toBeTruthy());
      await fireEvent.click(byId(`gc-${id}`)!);
      await waitFor(() => expect(text()).toBe(body));
    }

    it('takes a change back and forth with the buttons, and saves the result each time', async () => {
      const c = core();
      render(NotesPage);
      await openNote('n1', 'sữa');
      expect([off('gc-hoan-tac'), off('gc-lam-lai')]).toEqual([true, true]);
      await fireEvent.click(byId('gc-gach-dong')!);
      await waitFor(() => expect(c.store.n1.body).toBe('- sữa'), { timeout: 2000 });
      expect([off('gc-hoan-tac'), off('gc-lam-lai')]).toEqual([false, true]);
      await fireEvent.click(byId('gc-hoan-tac')!);
      expect([off('gc-hoan-tac'), off('gc-lam-lai')]).toEqual([true, false]);
      await waitFor(() => expect(c.store.n1.body).toBe('sữa'), { timeout: 2000 });
      await fireEvent.click(byId('gc-lam-lai')!);
      await waitFor(() => expect(c.store.n1.body).toBe('- sữa'), { timeout: 2000 });
      expect(c.inputsOf('note.save').map((i) => i.version)).toEqual(['v1', 'v2', 'v3']);
    });

    it('listens to Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z in the text and after ticking a box', async () => {
      const c = core();
      c.store.n1.body = '- [ ] sữa';
      render(NotesPage);
      await waitFor(() => expect(byId('gc-n1')).toBeTruthy());
      await fireEvent.click(byId('gc-n1')!);
      const box = () => content().querySelector<HTMLInputElement>('.nd-o')!;
      await waitFor(() => expect(box()).toBeTruthy());
      for (const target of [document.body, content()]) {
        await fireEvent.click(box());
        expect(box().checked).toBe(true);
        await key(target, 'z', 90);
        expect(box().checked).toBe(false);
        await key(target, 'y', 89);
        expect(box().checked).toBe(true);
        await key(target, 'z', 90);
        expect(box().checked).toBe(false);
        await key(target, 'Z', 90, true);
        expect(box().checked).toBe(true);
        await key(target, 'z', 90);
      }
    });

    it('redoes with Ctrl+Shift+Z while Caps Lock is on', async () => {
      core();
      render(NotesPage);
      await openNote('n1', 'sữa');
      await fireEvent.click(byId('gc-gach-dong')!);
      const first = text();
      await fireEvent.click(byId('gc-dam')!);
      const both = text();
      await key(content(), 'Z', 90);
      expect(text()).toBe(first);
      await key(content(), 'z', 90, true);
      expect(text()).toBe(both);
    });

    it('takes back the title in the same order as the text', async () => {
      const c = core();
      render(NotesPage);
      await openNote('n1', 'sữa');
      await type('Đ');
      await type('Đi');
      await fireEvent.click(byId('gc-gach-dong')!);
      await key(byId('gc-ten')!, 'z', 90);
      expect([titleValue(), text()]).toEqual(['Đi', 'sữa']);
      await key(byId('gc-ten')!, 'z', 90);
      expect([titleValue(), text()]).toEqual(['Mua sắm', 'sữa']);
      await key(byId('gc-ten')!, 'y', 89);
      expect(titleValue()).toBe('Đi');
      await waitFor(() => expect(c.store.n1).toMatchObject({ title: 'Đi', body: 'sữa' }), { timeout: 2000 });
    });

    it('never reaches into another note', async () => {
      const c = core();
      c.store.n3 = { title: 'Khác', body: 'riêng', n: 1 };
      render(NotesPage);
      await openNote('n1', 'sữa');
      await type('Đi chợ');
      await fireEvent.click(byId('gc-gach-dong')!);
      await openNote('n3', 'riêng');
      expect([off('gc-hoan-tac'), off('gc-lam-lai')]).toEqual([true, true]);
      for (const target of [byId('gc-ten')!, content()]) await key(target, 'z', 90);
      expect([titleValue(), text()]).toEqual(['Khác', 'riêng']);
      expect(c.store.n1).toMatchObject({ title: 'Đi chợ', body: '- sữa' });
      expect(c.inputsOf('note.save').every((i) => i.id === 'n1')).toBe(true);
    });

    it('leaves what another device wrote alone', async () => {
      const c = core();
      render(NotesPage);
      await openNote('n1', 'sữa');
      await type('Đi chợ');
      await fireEvent.click(byId('gc-gach-dong')!);
      await waitFor(() => expect(c.store.n1).toMatchObject({ title: 'Đi chợ', body: '- sữa' }), { timeout: 2000 });
      c.store.n1 = { title: 'Chợ sớm', body: '- sữa\ntrứng', n: 9 };
      c.fromOtherDevice();
      await waitFor(() => expect(titleValue()).toBe('Chợ sớm'));
      await fireEvent.click(byId('gc-hoan-tac')!);
      await fireEvent.click(byId('gc-hoan-tac')!);
      expect([titleValue(), text()]).toEqual(['Chợ sớm', 'sữa\ntrứng']);
      await waitFor(() => expect(c.store.n1).toMatchObject({ title: 'Chợ sớm', body: 'sữa\ntrứng' }), { timeout: 2000 });
      expect(c.inputsOf('note.save').at(-1)!.version).toBe('v9');
    });
  });

  const paper = (el: HTMLElement | null) => el!.style.getPropertyValue('--be-mat');
  const paperOf = (id: string) => NOTE_LOOKS.find((l) => l.id === id)!.paper;
  async function openColors() {
    await fireEvent.click(byId('gc-cai-dat')!);
    await fireEvent.click(byId('gc-mau')!);
  }
  const pick = (id: string) => fireEvent.click(byId(`gc-mau-${id}`)!.querySelector('input')!);

  it('colours the open note and its card, without touching the text', async () => {
    const c = core();
    render(NotesPage);
    await waitFor(() => expect(byId('gc-n1')).toBeTruthy());
    await fireEvent.click(byId('gc-n1')!);
    await waitFor(() => expect(byId('gc-cai-dat')).toBeTruthy());
    await openColors();
    const picker = byId('gc-bang-mau')!;
    expect([...picker.querySelectorAll('legend')].map((l) => l.textContent)).toEqual(['Màu', 'Chủ đề']);
    expect(getByRole(picker, 'radio', { checked: true })).toBe(getByRole(picker, 'radio', { name: 'Mặc định' }));

    await pick('yellow');
    await pick('night');
    await waitFor(() => expect(c.store.n1.color).toBe('night'));
    expect(getByRole(picker, 'radio', { checked: true })).toBe(getByRole(picker, 'radio', { name: 'Đêm sao' }));
    for (const el of [byId('soan-ghi-chu'), byId('gc-n1')]) expect(paper(el)).toBe(paperOf('night'));
    expect(byId('gc-trang-thai')!.textContent).toBe('Đã lưu');
    expect(c.inputsOf('note.save')).toEqual([]);

    await pick('mac-dinh');
    await waitFor(() => expect(c.inputsOf('note.setColor').at(-1)).toEqual({ id: 'n1', color: null }));
    expect(paper(byId('soan-ghi-chu'))).toBe('');
    await fireEvent.keyDown(window, { key: 'Escape' });
    expect(byId('gc-bang-mau')).toBeNull();
  });

  it('gives a new note its colour once it has words', async () => {
    const c = core();
    render(NotesPage);
    await fireEvent.click(byId('nut-them-ghi-chu')!);
    await waitFor(() => expect(byId('gc-cai-dat')).toBeTruthy());
    await openColors();
    await pick('blossom');
    expect(paper(byId('soan-ghi-chu'))).toBe(paperOf('blossom'));
    expect(c.inputsOf('note.create')).toEqual([]);
    await type('Ý tưởng');
    await waitFor(() => expect(c.store.n2?.color).toBe('blossom'), { timeout: 2000 });
  });

  it('goes back to the stored colour when the new one cannot be saved', async () => {
    core({
      'note.setColor': () => {
        throw appError('IO', 'Không lưu được');
      }
    });
    render(NotesPage);
    await waitFor(() => expect(byId('gc-n1')).toBeTruthy());
    await fireEvent.click(byId('gc-n1')!);
    await waitFor(() => expect(byId('gc-cai-dat')).toBeTruthy());
    await openColors();
    await pick('pink');
    await waitFor(() => expect(toastState.message).toBe('Không lưu được'));
    expect(paper(byId('soan-ghi-chu'))).toBe('');
  });

  it('shows a colour chosen elsewhere at once, also while words here are unsaved', async () => {
    const c = core();
    render(NotesPage);
    await waitFor(() => expect(byId('gc-n1')).toBeTruthy());
    await fireEvent.click(byId('gc-n1')!);
    await waitFor(() => expect(text()).toBe('sữa'));
    await type('Đang gõ');
    c.store.n1.color = 'sea';
    c.fromOtherDevice();
    await waitFor(() => expect(paper(byId('soan-ghi-chu'))).toBe(paperOf('sea')));
    expect((byId('gc-ten') as HTMLInputElement).value).toBe('Đang gõ');
    c.store.n1.color = 'only-in-a-newer-app';
    c.fromOtherDevice();
    await waitFor(() => expect(paper(byId('soan-ghi-chu'))).toBe(''));
    await waitFor(() => expect(c.store.n1).toMatchObject({ title: 'Đang gõ', color: 'only-in-a-newer-app' }), { timeout: 2000 });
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

  it('deletes from the settings of the open note only', async () => {
    const c = core();
    render(NotesPage);
    await waitFor(() => expect(byId('gc-n1')).toBeTruthy());
    await fireEvent.click(byId('gc-n1')!);
    await waitFor(() => expect(byId('gc-cai-dat')).toBeTruthy());
    expect(byId('gc-xoa')).toBeNull();
    await fireEvent.click(byId('gc-cai-dat-chung')!);
    expect(byId('gc-xoa')).toBeNull();
    await fireEvent.click(byId('gc-cai-dat')!);
    expect(byId('gc-xoa')!.textContent).toBe('Xóa ghi chú');
    await fireEvent.click(byId('gc-xoa')!);
    expect(byId('gc-menu-cai-dat')).toBeNull();
    expect(c.inputsOf('note.delete')).toEqual([]);
    await confirmState.onConfirm!();
    expect(c.inputsOf('note.delete')).toEqual([{ id: 'n1' }]);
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

    it('has the title on its bar, no format buttons, and a status only when saving fails', async () => {
      let refuse = false;
      const c = core(quiet);
      const save = api.noteSave;
      vi.spyOn(api, 'noteSave').mockImplementation((...a) => (refuse ? Promise.reject(appError('IO', 'Đầy ổ')) : save(...a)));
      float('n1');
      await waitFor(() => expect(text()).toBe('sữa'));
      expect(byId('gc-thanh-noi')!.contains(byId('gc-ten'))).toBe(true);
      expect(document.querySelector('[role=toolbar]')).toBeNull();
      expect(byId('gc-trang-thai')!.textContent).toBe('');
      refuse = true;
      await type('Khác');
      await fireEvent.blur(window);
      await waitFor(() => expect(byId('gc-trang-thai')!.textContent).toBe('Chưa lưu được'));
      vi.restoreAllMocks();
      await fireEvent.blur(window);
      await waitFor(() => expect(byId('gc-trang-thai')!.textContent).toBe(''));
      expect(c.store.n1.title).toBe('Khác');
    });

    it('takes the colour of its note over the whole window, also when it changes elsewhere', async () => {
      const c = core(quiet);
      c.store.n1.color = 'green';
      float('n1');
      const whole = () => paper(byId('gc-thanh-noi')!.parentElement);
      await waitFor(() => expect(whole()).toBe(paperOf('green')));
      c.store.n1.color = 'night';
      c.fromOtherDevice();
      await waitFor(() => expect(whole()).toBe(paperOf('night')));
      expect(c.inputsOf('note.setColor')).toEqual([]);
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
