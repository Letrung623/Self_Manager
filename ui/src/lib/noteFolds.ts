import {
  codeFolding,
  foldable,
  foldedRanges,
  foldEffect,
  forceParsing,
  syntaxTree,
  syntaxTreeAvailable,
  unfoldEffect
} from '@codemirror/language';
import type { EditorState, Extension, Range } from '@codemirror/state';
import { reveal } from './motion';
import { Decoration, type DecorationSet, EditorView, ViewPlugin, type ViewUpdate, WidgetType } from '@codemirror/view';

type Section = { from: number; to: number };

const HEADING = /^\s{0,3}#{1,6}(\s|$)/;
const PARSE_MS = 200;

/** What a heading hides when folded: from the end of its line to the end of its section. */
export function sectionAt(state: EditorState, pos: number): Section | null {
  const line = state.doc.lineAt(pos);
  return HEADING.test(line.text) ? foldable(state, line.from, line.to) : null;
}

function foldFrom(state: EditorState, from: number): Section | null {
  let found: Section | null = null;
  foldedRanges(state).between(from, from, (a, b) => {
    if (a === from) found = { from: a, to: b };
  });
  return found;
}

function openSection(view: EditorView, section: Section) {
  view.dispatch({ effects: unfoldEffect.of(section) });
  reveal(
    [...view.contentDOM.children].filter((line) => {
      const at = view.posAtDOM(line);
      return at > section.from && at <= section.to;
    })
  );
}

export function toggleSection(view: EditorView, pos: number): boolean {
  forceParsing(view, view.state.doc.length, PARSE_MS);
  const { state } = view;
  const folded = foldFrom(state, state.doc.lineAt(pos).to);
  if (folded) {
    openSection(view, folded);
    return true;
  }
  const section = sectionAt(state, pos);
  if (!section) return false;
  const { from, to } = state.selection.main;
  const hidden = to > section.from && from <= section.to;
  view.dispatch({ effects: foldEffect.of(section), selection: hidden ? { anchor: section.from } : undefined });
  return true;
}

class FoldButton extends WidgetType {
  constructor(readonly folded: boolean) {
    super();
  }

  eq(other: FoldButton) {
    return other.folded === this.folded;
  }

  /** Keeps the button, so that its arrow can turn. */
  updateDOM(button: HTMLElement) {
    button.setAttribute('aria-label', this.folded ? 'Mở rộng mục' : 'Thu gọn mục');
    button.setAttribute('aria-expanded', String(!this.folded));
    return true;
  }

  toDOM(view: EditorView) {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'nd-gap';
    button.dataset.id = 'gc-gap';
    button.append(Object.assign(document.createElement('span'), { textContent: '▾', ariaHidden: 'true' }));
    this.updateDOM(button);
    button.addEventListener('mousedown', (e) => e.preventDefault());
    button.addEventListener('click', (e) => {
      e.preventDefault();
      toggleSection(view, view.posAtDOM(button));
    });
    return button;
  }
}

const BUTTONS = [false, true].map((folded) => Decoration.widget({ widget: new FoldButton(folded), side: -1 }));

function foldButtons(view: EditorView): DecorationSet {
  const { state } = view;
  const buttons: Range<Decoration>[] = [];
  for (const { from, to } of view.visibleRanges) {
    for (let at = from; at <= to; ) {
      const line = state.doc.lineAt(at);
      if (sectionAt(state, line.from)) buttons.push(BUTTONS[foldFrom(state, line.to) ? 1 : 0].range(line.from));
      at = line.to + 1;
    }
  }
  return Decoration.set(buttons, true);
}

const headingButtons = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;

    constructor(view: EditorView) {
      this.decorations = foldButtons(view);
    }

    update(u: ViewUpdate) {
      const parsed = syntaxTree(u.startState) !== syntaxTree(u.state);
      const refolded = foldedRanges(u.startState) !== foldedRanges(u.state);
      if (u.docChanged || u.viewportChanged || parsed || refolded) this.decorations = foldButtons(u.view);
    }
  },
  { decorations: (p) => p.decorations }
);

/** Opens a fold that no longer covers exactly its heading's section, so no text stays hidden without a heading. */
const openStaleFolds = EditorView.updateListener.of(({ state, startState, docChanged, view }) => {
  if (!docChanged && syntaxTree(startState) === syntaxTree(state)) return;
  if (!foldedRanges(state).size) return;
  const parsed = syntaxTreeAvailable(state, state.doc.length);
  const stale: Section[] = [];
  foldedRanges(state).between(0, state.doc.length, (from, to) => {
    const line = state.doc.lineAt(from);
    const heading = line.to === from && HEADING.test(line.text);
    if (!heading || (parsed && sectionAt(state, from)?.to !== to)) stale.push({ from, to });
  });
  if (stale.length) view.dispatch({ effects: stale.map((s) => unfoldEffect.of(s)) });
});

export const headingFolds: Extension = [
  codeFolding({
    placeholderDOM(_, onclick) {
      const more = document.createElement('span');
      more.className = 'nd-con';
      more.textContent = '…';
      more.title = 'Mở rộng mục';
      more.addEventListener('click', onclick);
      return more;
    }
  }),
  headingButtons,
  openStaleFolds
];
