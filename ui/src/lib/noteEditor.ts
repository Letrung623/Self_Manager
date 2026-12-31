import {
  defaultKeymap,
  history,
  historyKeymap,
  indentLess,
  indentMore,
  invertedEffects,
  redo,
  redoDepth,
  undo,
  undoDepth
} from '@codemirror/commands';
import { markdown } from '@codemirror/lang-markdown';
import { ensureSyntaxTree, indentUnit, syntaxTree } from '@codemirror/language';
import {
  Annotation,
  EditorSelection,
  EditorState,
  type Extension,
  type Line,
  Prec,
  type Range,
  type StateCommand,
  StateEffect,
  StateField,
  Transaction,
  type TransactionSpec
} from '@codemirror/state';
import {
  Decoration,
  type DecorationSet,
  EditorView,
  keymap,
  placeholder,
  ViewPlugin,
  type ViewUpdate,
  WidgetType
} from '@codemirror/view';
import { Strikethrough, TaskList } from '@lezer/markdown';
import { headingFolds, toggleSection } from './noteFolds';
import { fillMissing, htmlWithImages, imageIdOf, imageLink, imagePicture, onAndroid } from './noteImages';

const LINE_START = /^(\s*)(#{1,6}\s+|(?:[-*+]|\d+[.)])\s+(?:\[[ xX]\](?:\s+|$))?)?/;
const TASK = /^\s*(?:[-*+]|\d+[.)])\s+\[[ xX]\](?:\s|$)/;
const BULLET = /^\s*[-*+]\s+/;

function changeLineStarts(state: EditorState, next: (texts: string[]) => string): TransactionSpec {
  const numbers = new Set<number>();
  for (const r of state.selection.ranges) {
    const last = state.doc.lineAt(r.to).number;
    for (let n = state.doc.lineAt(r.from).number; n <= last; n++) numbers.add(n);
  }
  const all = [...numbers].map((n) => state.doc.line(n));
  const filled = all.filter((l) => l.text.trim());
  const lines = filled.length ? filled : all.slice(0, 1);
  const start = next(lines.map((l) => l.text));
  const changes = state.changes(
    lines.map((l) => {
      const [whole, indent] = LINE_START.exec(l.text)!;
      return { from: l.from + indent.length, to: l.from + whole.length, insert: start };
    })
  );
  return { changes, selection: state.selection.map(changes, 1) };
}

type Target = Parameters<StateCommand>[0];

function applyEdit({ state, dispatch }: Target, spec: TransactionSpec): true {
  dispatch(state.update(spec, { scrollIntoView: true, userEvent: 'input' }));
  return true;
}

const lineCommand =
  (next: (texts: string[]) => string): StateCommand =>
  (target) =>
    applyEdit(target, changeLineStarts(target.state, next));

export const toggleTask = lineCommand((texts) => (texts.every((t) => TASK.test(t)) ? '' : '- [ ] '));

export const toggleList = lineCommand((texts) =>
  texts.every((t) => BULLET.test(t) && !TASK.test(t)) ? '' : '- '
);

export const cycleHeading = lineCommand(([first]) => {
  const level = /^\s*(#{1,6})\s/.exec(first)?.[1].length ?? 0;
  return level >= 3 ? '' : `${'#'.repeat(level + 1)} `;
});

export const toggleBold: StateCommand = (target) => {
  const { state } = target;
  const spec = state.changeByRange((range) => {
    const { from, to } = range.empty ? (state.wordAt(range.head) ?? range) : range;
    const around = state.sliceDoc(Math.max(0, from - 2), from) === '**' && state.sliceDoc(to, to + 2) === '**';
    if (around) {
      return {
        changes: [
          { from: from - 2, to: from },
          { from: to, to: to + 2 }
        ],
        range: EditorSelection.range(range.anchor - 2, range.head - 2)
      };
    }
    const text = state.sliceDoc(from, to);
    if (text.length > 4 && text.startsWith('**') && text.endsWith('**')) {
      return { changes: { from, to, insert: text.slice(2, -2) }, range: EditorSelection.range(from, to - 4) };
    }
    return {
      changes: [
        { from, insert: '**' },
        { from: to, insert: '**' }
      ],
      range: EditorSelection.range(range.anchor + 2, range.head + 2)
    };
  });
  return applyEdit(target, spec);
};

const FENCE = /^\s*```/;
const QUOTE_FENCE = /^\s*(?:'''|""")\s*$/;
const FENCE_START = /^\s*(?:```|'''|""")\s*([\w+#.-]*)\s*$/;

function codeBlockAt(state: EditorState, pos: number) {
  const { to } = state.doc.lineAt(pos);
  let node = ensureSyntaxTree(state, to, 200)?.resolveInner(to, -1) ?? null;
  while (node && node.name !== 'FencedCode') node = node.parent;
  return node;
}

export const toggleCode: StateCommand = (target) => {
  const { state } = target;
  const { from, to: head } = state.selection.main;
  const to = head > from && head === state.doc.lineAt(head).from ? head - 1 : head;
  const block = codeBlockAt(state, from);
  if (block) {
    const first = state.doc.lineAt(block.from);
    const last = state.doc.lineAt(block.to);
    const closed = last.number > first.number && block.getChildren('CodeMark').length > 1;
    const marked = state.sliceDoc(first.from, block.from).trim() !== '';
    const changes = [{ from: marked ? block.from : first.from, to: Math.min(first.to + 1, state.doc.length) }];
    if (closed) changes.push({ from: Math.max(last.from - 1, changes[0].to), to: last.to });
    return applyEdit(target, { changes });
  }
  const start = state.doc.lineAt(from);
  const end = state.doc.lineAt(codeBlockAt(state, to)?.to ?? to);
  let lines = state.sliceDoc(start.from, end.to).split('\n');
  if (lines.length > 1 && QUOTE_FENCE.test(lines[0])) {
    lines = lines.slice(1, QUOTE_FENCE.test(lines[lines.length - 1]) ? -1 : undefined);
  }
  const code = lines.join('\n');
  const ticks = Math.max(2, ...[...code.matchAll(/^\s*(`{3,})/gm)].map((m) => m[1].length)) + 1;
  const fence = '`'.repeat(ticks);
  const below = end.to === state.doc.length ? '\n' : '';
  return applyEdit(target, {
    changes: { from: start.from, to: end.to, insert: `${fence}\n${code}\n${fence}${below}` },
    selection: { anchor: start.from + ticks + 1 + code.length }
  });
};

const BARE_FENCE = /^\s*```\s*$/;
const indentOf = (text: string) => /^\s*/.exec(text)![0];

function quoteLines(state: EditorState, n: number, step: 1 | -1) {
  const found = [];
  for (n += step; n >= 1 && n <= state.doc.lines; n += step) {
    const line = state.doc.line(n);
    if (FENCE.test(line.text)) break;
    if (step < 0 ? FENCE_START.test(line.text) : QUOTE_FENCE.test(line.text)) found.push(line);
  }
  return found;
}

function closesTwice(state: EditorState, line: Line, block: { from: number; to: number }, fencesBelow: number): boolean {
  if (line.number === state.doc.lines || !BARE_FENCE.test(state.doc.line(line.number + 1).text)) return false;
  if (BARE_FENCE.test(line.text)) return fencesBelow % 2 === 1;
  const first = state.doc.lineAt(block.from);
  if (!QUOTE_FENCE.test(line.text) || indentOf(line.text) !== indentOf(first.text)) return false;
  const code = state.sliceDoc(Math.min(first.to + 1, line.from), line.from);
  return code.trim() !== '' && (code.split(line.text.trim()).length - 1) % 2 === 0;
}

export const openCodeBlock: StateCommand = (target) => {
  const { state } = target;
  const { empty, head } = state.selection.main;
  const line = state.doc.lineAt(head);
  const start = FENCE_START.exec(line.text);
  if (!empty || head !== line.to || !start) return false;
  const send = (changes: { from: number; to?: number; insert?: string }[], anchor: number) =>
    applyEdit(target, { changes, selection: { anchor } });

  let fencesBelow = 0;
  for (let n = line.number + 1; n <= state.doc.lines; n++) if (FENCE.test(state.doc.line(n).text)) fencesBelow++;
  const block = codeBlockAt(state, head);
  if (block && block.from < line.from) {
    if (!closesTwice(state, line, block, fencesBelow)) return false;
    const end = state.doc.line(line.number + 1).to;
    const last = end === state.doc.length;
    const changes = [{ from: line.from, to: line.to + 1, insert: '' }];
    if (last) changes.push({ from: end, to: end, insert: '\n' });
    return send(changes, end + 1 - (line.to + 1 - line.from));
  }

  const indent = indentOf(line.text);
  const opening = `${indent}\`\`\`${start[1]}`;
  if (FENCE.test(line.text)) {
    if (fencesBelow % 2) return false;
  } else {
    const above = quoteLines(state, line.number, -1);
    if (!start[1] && above.length % 2) {
      const first = above[0];
      const fence = `${indentOf(first.text)}\`\`\`${FENCE_START.exec(first.text)![1]}`;
      const closing = `${indent}\`\`\`\n`;
      return send(
        [
          { from: first.from, to: first.to, insert: fence },
          { from: line.from, to: line.to, insert: closing }
        ],
        line.from + fence.length - first.length + closing.length
      );
    }
    const below = quoteLines(state, line.number, 1);
    if (below.length % 2) {
      const end = below[0];
      return send(
        [
          { from: line.from, to: line.to, insert: `${opening}\n${indent}` },
          { from: end.from, to: end.to, insert: `${indentOf(end.text)}\`\`\`` }
        ],
        line.from + opening.length + 1 + indent.length
      );
    }
  }
  const below = line.to === state.doc.length ? '\n' : '';
  return send(
    [{ from: line.from, to: line.to, insert: `${opening}\n${indent}\n${indent}\`\`\`${below}` }],
    line.from + opening.length + 1 + indent.length
  );
};

export function toggleTaskAt(state: EditorState, pos: number): TransactionSpec | null {
  const line = state.doc.lineAt(pos);
  const mark = /\[[ xX]\]/.exec(line.text.slice(pos - line.from));
  if (!mark) return null;
  const at = pos + mark.index + 1;
  return {
    changes: { from: at, to: at + 1, insert: mark[0] === '[ ]' ? 'x' : ' ' },
    userEvent: 'input'
  };
}

class TaskBox extends WidgetType {
  constructor(readonly done: boolean) {
    super();
  }

  eq(other: TaskBox) {
    return other.done === this.done;
  }

  updateDOM(box: HTMLElement) {
    (box as HTMLInputElement).checked = this.done;
    return true;
  }

  toDOM(view: EditorView) {
    const box = document.createElement('input');
    box.type = 'checkbox';
    box.className = 'o-tick nd-o';
    box.checked = this.done;
    box.setAttribute('aria-label', 'Đã xong');
    box.addEventListener('mousedown', (e) => e.preventDefault());
    box.addEventListener('click', () => {
      const spec = toggleTaskAt(view.state, view.posAtDOM(box));
      if (spec) view.dispatch(spec);
    });
    return box;
  }
}

class Bullet extends WidgetType {
  eq() {
    return true;
  }

  toDOM() {
    const dot = document.createElement('span');
    dot.className = 'nd-cham';
    dot.textContent = '•';
    return dot;
  }
}

class Picture extends WidgetType {
  constructor(readonly id: string) {
    super();
  }

  eq(other: Picture) {
    return other.id === this.id;
  }

  toDOM() {
    return imagePicture(this.id);
  }

  ignoreEvent(e: Event) {
    return e.type !== 'mousedown';
  }
}

const HIDE = Decoration.replace({});
const DOT = Decoration.replace({ widget: new Bullet() });
const BOXES = [false, true].map((done) => Decoration.replace({ widget: new TaskBox(done) }));
const INLINE: Record<string, Decoration> = {
  StrongEmphasis: Decoration.mark({ class: 'nd-dam' }),
  Emphasis: Decoration.mark({ class: 'nd-nghieng' }),
  Strikethrough: Decoration.mark({ class: 'nd-gach' }),
  InlineCode: Decoration.mark({ class: 'nd-ma' }),
  Link: Decoration.mark({ class: 'nd-link' })
};
const INLINE_MARKS = new Set(['EmphasisMark', 'StrikethroughMark', 'CodeMark']);

export function liveMarks(
  state: EditorState,
  ranges: readonly { from: number; to: number }[],
  focused: boolean
): { shown: DecorationSet; boxes: DecorationSet } {
  const shown: Range<Decoration>[] = [];
  const boxes: Range<Decoration>[] = [];
  const touched = (from: number, to: number) =>
    focused && state.selection.ranges.some((r) => r.from <= to && r.to >= from);
  const lineTouched = (pos: number) => {
    const line = state.doc.lineAt(pos);
    return touched(line.from, line.to);
  };
  const eachLine = (from: number, to: number, cls: string) => {
    const deco = Decoration.line({ class: cls });
    const last = state.doc.lineAt(to).number;
    for (let n = state.doc.lineAt(from).number; n <= last; n++) shown.push(deco.range(state.doc.line(n).from));
  };
  const withSpace = (to: number) => (state.sliceDoc(to, to + 1) === ' ' ? to + 1 : to);

  for (const { from, to } of ranges) {
    syntaxTree(state).iterate({
      from,
      to,
      enter: ({ name, from, to, node }) => {
        const heading = /^ATXHeading(\d)$/.exec(name);
        if (heading) return eachLine(from, from, `nd-h${heading[1]}`);
        if (name === 'HeaderMark' || name === 'QuoteMark') {
          if (!lineTouched(from)) shown.push(HIDE.range(from, withSpace(to)));
          return;
        }
        if (name === 'Image') {
          const id = imageIdOf(state.sliceDoc(from, to));
          if (!id) return;
          const picture = Decoration.replace({ widget: new Picture(id) }).range(from, to);
          shown.push(picture);
          boxes.push(picture);
          return false;
        }
        if (name === 'Blockquote') return eachLine(from, to, 'nd-trich');
        if (name === 'FencedCode') {
          eachLine(from, to, 'nd-khoi-ma');
          eachLine(from, from, 'nd-ma-dau');
          eachLine(to, to, 'nd-ma-cuoi');
          if (!touched(from, to)) {
            for (const mark of node.getChildren('CodeMark')) shown.push(HIDE.range(mark.from, mark.to));
          }
          return false;
        }
        if (name === 'HorizontalRule') {
          if (!lineTouched(from)) {
            eachLine(from, from, 'nd-ke');
            shown.push(HIDE.range(from, to));
          }
          return;
        }
        if (INLINE[name]) {
          shown.push(INLINE[name].range(from, to));
          return;
        }
        if (INLINE_MARKS.has(name) && node.parent && !touched(node.parent.from, node.parent.to)) {
          shown.push(HIDE.range(from, to));
          return;
        }
        if (name !== 'ListMark') return;
        const marker = node.parent?.getChild('Task')?.getChild('TaskMarker');
        const bullet = node.parent?.parent?.name === 'BulletList';
        if (marker) {
          const done = state.sliceDoc(marker.from, marker.to) !== '[ ]';
          const box = BOXES[done ? 1 : 0].range(bullet ? from : marker.from, marker.to);
          shown.push(box);
          boxes.push(box);
          eachLine(from, from, done ? 'nd-viec nd-xong' : 'nd-viec');
        } else if (bullet && !touched(from, to)) {
          shown.push(DOT.range(from, to));
        }
      }
    });
  }
  return { shown: Decoration.set(shown, true), boxes: Decoration.set(boxes, true) };
}

const livePreview = ViewPlugin.fromClass(
  class {
    marks: ReturnType<typeof liveMarks>;

    constructor(view: EditorView) {
      this.marks = liveMarks(view.state, view.visibleRanges, view.hasFocus);
    }

    update(u: ViewUpdate) {
      const parsed = syntaxTree(u.startState) !== syntaxTree(u.state);
      if (u.docChanged || u.selectionSet || u.viewportChanged || u.focusChanged || parsed) {
        this.marks = liveMarks(u.state, u.view.visibleRanges, u.view.hasFocus);
      }
    }
  },
  {
    decorations: (p) => p.marks.shown,
    provide: (plugin) => EditorView.atomicRanges.of((view) => view.plugin(plugin)?.marks.boxes ?? Decoration.none)
  }
);

const inList = (state: EditorState) => LINE_START.exec(state.doc.lineAt(state.selection.main.head).text)?.[2] !== undefined;

const imagesOf = (data: DataTransfer | null) => [...(data?.files ?? [])].filter((f) => f.type.startsWith('image/'));

function copyWithImages(e: ClipboardEvent, view: EditorView): boolean {
  const { from, to, empty } = view.state.selection.main;
  const text = view.state.sliceDoc(from, to);
  const html = empty ? null : htmlWithImages(text);
  if (!html || !e.clipboardData) return false;
  e.preventDefault();
  e.clipboardData.setData('text/plain', text);
  e.clipboardData.setData('text/html', html);
  if (e.type === 'cut') view.dispatch(view.state.replaceSelection(''), { userEvent: 'delete.cut' });
  return true;
}

const External = Annotation.define<boolean>();
const FROM_OTHER_DEVICE = [External.of(true), Transaction.addToHistory.of(false)];

type Title = { text: string; epoch: number };
const setTitle = StateEffect.define<Title>();

/** The title shares the history of the text. A title from another device starts a new epoch, so older steps cannot undo it. */
const titleField = StateField.define<Title>({
  create: () => ({ text: '', epoch: 0 }),
  update(now, tr) {
    for (const e of tr.effects) if (e.is(setTitle) && e.value.epoch >= now.epoch) now = e.value;
    return now;
  }
});
const titleHistory = invertedEffects.of((tr) =>
  tr.effects.some((e) => e.is(setTitle)) ? [setTitle.of(tr.startState.field(titleField))] : []
);
const TITLE_STEP_MS = 500;

export const noteLanguage: Extension = markdown({
  extensions: [
    Strikethrough,
    TaskList,
    { remove: ['SetextHeading', 'IndentedCode', 'HTMLBlock', 'HTMLTag'] }
  ],
  completeHTMLTags: false,
  pasteURLAsLink: false
});

export function createNoteEditor(options: {
  parent: HTMLElement;
  title: string;
  doc: string;
  onEdit: (text: string) => void;
  onTitle: (text: string) => void;
  onHistory: (can: { undo: boolean; redo: boolean }) => void;
  onImages: (files: Blob[]) => void;
  onHiddenPaste: () => void;
}) {
  let titleTypedAt = 0;
  const view = new EditorView({
    parent: options.parent,
    state: EditorState.create({
      doc: options.doc,
      extensions: [
        history(),
        titleField.init(() => ({ text: options.title, epoch: 0 })),
        titleHistory,
        noteLanguage,
        indentUnit.of('\t'),
        livePreview,
        headingFolds,
        Prec.highest(keymap.of([{ key: 'Enter', run: openCodeBlock }])),
        // Not a key binding: with Caps Lock on, CodeMirror reads Ctrl+Shift+Z as Ctrl+Z.
        Prec.highest(
          EditorView.domEventHandlers({
            keydown(e, view) {
              if (!e.ctrlKey || !e.shiftKey || e.altKey || e.key.toLowerCase() !== 'z') return false;
              e.preventDefault();
              redo(view);
              return true;
            }
          })
        ),
        EditorView.lineWrapping,
        placeholder('Viết gì đó… Gõ “# ” để có tiêu đề, “- [ ] ” để có ô tick'),
        EditorView.contentAttributes.of({
          'aria-label': 'Nội dung ghi chú',
          'data-id': 'gc-noi-dung',
          autocapitalize: 'sentences'
        }),
        EditorView.domEventHandlers({
          copy: copyWithImages,
          cut: copyWithImages,
          paste(e) {
            const files = imagesOf(e.clipboardData);
            const text = e.clipboardData?.getData('text/plain').trim() ?? '';
            const hidden = onAndroid() && (!text || text.startsWith('content://'));
            if (!hidden && (!files.length || text)) return false;
            e.preventDefault();
            if (hidden) options.onHiddenPaste();
            else options.onImages(files);
            return true;
          },
          drop(e, view) {
            const files = imagesOf(e.dataTransfer);
            if (!files.length) return false;
            e.preventDefault();
            const at = view.posAtCoords({ x: e.clientX, y: e.clientY });
            if (at !== null) view.dispatch({ selection: { anchor: at } });
            options.onImages(files);
            return true;
          }
        }),
        keymap.of([
          { key: 'Mod-b', run: toggleBold },
          { key: 'Ctrl-Shift-[', run: (v) => toggleSection(v, v.state.selection.main.head) },
          { key: 'Tab', run: (v) => inList(v.state) && indentMore(v), shift: (v) => inList(v.state) && indentLess(v) },
          ...historyKeymap,
          ...defaultKeymap
        ]),
        EditorView.updateListener.of((u) => {
          const title = u.state.field(titleField);
          const titleChanged = title !== u.startState.field(titleField);
          if (!u.docChanged && !titleChanged) return;
          titleTypedAt = 0;
          options.onHistory({ undo: undoDepth(u.state) > 0, redo: redoDepth(u.state) > 0 });
          if (u.transactions.some((t) => t.annotation(External))) return;
          if (u.docChanged) options.onEdit(u.state.doc.toString());
          if (titleChanged) options.onTitle(title.text);
        })
      ]
    })
  });

  const showCursor = () => {
    if (!view.hasFocus) return;
    view.dispatch({
      effects: EditorView.scrollIntoView(view.state.selection.main.head, { y: 'nearest', yMargin: 70 })
    });
  };
  let justInserted = false;
  view.dom.addEventListener(
    'load',
    () => {
      view.requestMeasure();
      if (justInserted) showCursor();
      justInserted = false;
    },
    true
  );

  return {
    view,
    run(command: StateCommand) {
      command(view);
      view.focus();
    },
    undo: () => undo(view),
    redo: () => redo(view),
    typeTitle(text: string) {
      const now = Date.now();
      const sameStep = now - titleTypedAt < TITLE_STEP_MS;
      view.dispatch({
        effects: setTitle.of({ ...view.state.field(titleField), text }),
        annotations: sameStep ? Transaction.addToHistory.of(false) : []
      });
      titleTypedAt = now;
    },
    insertImage(name: string) {
      const { from, to } = view.state.selection.main;
      const before = view.state.doc.lineAt(from);
      const lead = view.state.sliceDoc(before.from, from).trim() ? '\n' : '';
      justInserted = true;
      const insert = `${lead}${imageLink(name)}\n`;
      view.dispatch({
        changes: { from, to, insert },
        selection: { anchor: from + insert.length },
        scrollIntoView: true,
        userEvent: 'input.paste'
      });
    },
    fillMissing: () => fillMissing(view.dom),
    showCursor,
    replace(title: string, text: string) {
      const { text: oldTitle, epoch } = view.state.field(titleField);
      if (oldTitle !== title) {
        view.dispatch({ effects: setTitle.of({ text: title, epoch: epoch + 1 }), annotations: FROM_OTHER_DEVICE });
      }
      const old = view.state.doc.toString();
      if (old === text) return;
      let start = 0;
      while (start < Math.min(old.length, text.length) && old[start] === text[start]) start++;
      let tail = 0;
      while (
        tail < Math.min(old.length, text.length) - start &&
        old[old.length - 1 - tail] === text[text.length - 1 - tail]
      ) {
        tail++;
      }
      view.dispatch({
        changes: { from: start, to: old.length - tail, insert: text.slice(start, text.length - tail) },
        annotations: FROM_OTHER_DEVICE
      });
    }
  };
}

export type NoteEditor = ReturnType<typeof createNoteEditor>;
