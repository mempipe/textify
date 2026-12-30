import {
  type EditorState,
  Facet,
  Prec,
  type Range,
  StateEffect,
  StateField,
  type Transaction,
} from '@codemirror/state'
import { Decoration, type DecorationSet, EditorView, keymap } from '@codemirror/view'
import type { MarkdownHost } from './host'
import { blockAt, drawnAt, resume, UNCOVER, userPlace } from './caret'
import { propertiesWidget } from './properties-form'
import { childOf, endOf, isFence, linesOf, noteOf, type SyntaxNode } from './syntax'
import { activeCell, tableWidget } from './table'

export type TableMode = 'rendered' | 'source'

export const tableMode = Facet.define<TableMode, TableMode>({
  combine: (values) => values[0] ?? 'rendered',
})

/** Draws the note again after the host's answers change. */
export const refreshEffect = StateEffect.define<null>()
export const refreshed = (tr: Transaction) => tr.effects.some((effect) => effect.is(refreshEffect))

/** Whether the caret or a selection is on any line from `from` to `to`. */
export function lineTouches(state: EditorState) {
  if (state.field(userPlace) !== 'text') return () => false
  const active = state.selection.ranges.map(({ from, to }) => ({
    from: state.doc.lineAt(from).from,
    to: state.doc.lineAt(to).to,
  }))
  return (from: number, to: number) => active.some((range) => from <= range.to && to >= range.from)
}

/** The blocks that no other holds, with the frontmatter. */
function blocksOf(state: EditorState) {
  const { frontmatter, blocks } = noteOf(state)
  return frontmatter ? [frontmatter, ...blocks] : blocks
}

/**
 * Whether a block that no other holds has hidden lines: frontmatter, a fence, an underlined heading
 * or a table.
 */
export function isConcealed(
  state: EditorState,
  block: SyntaxNode,
  touches = lineTouches(state),
): boolean {
  let can = block.kind === 'SetextHeading' || block.kind === 'Frontmatter'
  if (block.kind === 'Table')
    can =
      state.facet(tableMode) === 'rendered' &&
      // An indented table starts after the start of its line, where a click wouldn't find it.
      state.doc.lineAt(block.from).from === block.from
  else if (isFence(block)) {
    const { first, last } = linesOf(state.doc, block)
    // An open fence and an empty one keep their marks.
    can = childOf(block.children!.at(-1)!, 'EndFence') !== undefined && last - first >= 2
  }
  return can && !touches(block.from, endOf(block))
}

// Hiding a line removes a line break, and only a state field may do that.
function hiddenLines(state: EditorState, host: MarkdownHost): DecorationSet {
  const ranges: Range<Decoration>[] = []
  const { doc } = state
  const touches = lineTouches(state)
  const hide = (from: number, to: number) => ranges.push(Decoration.replace({}).range(from, to))
  for (const block of blocksOf(state)) {
    if (!isConcealed(state, block, touches)) continue
    const first = doc.lineAt(block.from)
    const last = doc.lineAt(endOf(block))
    if (block.kind === 'SetextHeading') hide(last.from - 1, last.to)
    else if (block.kind === 'Table' || block.kind === 'Frontmatter') {
      const widget =
        block.kind === 'Table' ? tableWidget(state, host, block) : propertiesWidget(state)
      ranges.push(Decoration.replace({ widget, block: true }).range(first.from, last.to))
    } else {
      // Each fence joins a line of code, and never the line outside the block.
      hide(first.from, first.to + 1)
      hide(last.from - 1, last.to)
    }
  }
  return Decoration.set(ranges)
}

export const lineHider = (host: MarkdownHost) =>
  StateField.define<DecorationSet>({
    create: (state) => hiddenLines(state, host),
    update: (value, tr) =>
      tr.docChanged ||
      tr.selection ||
      tr.reconfigured ||
      refreshed(tr) ||
      tr.state.field(activeCell) !== tr.startState.field(activeCell, false)
        ? hiddenLines(tr.state, host)
        : value,
    provide: (field) => EditorView.decorations.from(field),
  })

/**
 * Where an arrow key puts the caret when its own target `moved` is past a hidden line: on the fence
 * it crosses, the first or last row of a table, the end of frontmatter, or the underline of a heading
 * when moving up. The caret keeps its column. Null when there is no such line.
 */
export function hiddenLineLanding(
  state: EditorState,
  head: number,
  moved: number,
  forward: boolean,
): number | null {
  const { doc } = state
  const line = doc.lineAt(head)
  const probes = [moved]
  // CodeMirror jumps over a drawn table, so look at the next line first.
  if (forward && moved > line.to && line.to < doc.length) probes.unshift(line.to + 1)
  if (!forward && moved < line.from && line.from > 0) probes.unshift(line.from - 1)
  for (const probe of probes) {
    const block = blocksOf(state).find(
      (block) =>
        (/^(?:Frontmatter|SetextHeading|Table)$/.test(block.kind) || isFence(block)) &&
        block.from <= probe &&
        probe <= endOf(block),
    )
    if (!block) continue
    const inside = block.from <= head && head <= endOf(block)
    if (inside || !isConcealed(state, block) || (block.kind === 'SetextHeading' && forward))
      return null
    const edge = doc.lineAt(forward ? block.from : endOf(block))
    return edge.from + Math.min(head - line.from, edge.length)
  }
  return null
}

const enterHiddenLine = (forward: boolean) => (view: EditorView) => {
  const { main, ranges } = view.state.selection
  if (ranges.length > 1 || !main.empty) return false
  const moved = view.moveVertically(main, forward).head
  const target = hiddenLineLanding(view.state, main.head, moved, forward)
  if (target === null) return false
  // A drawn block has a field that takes the focus instead of the caret.
  const drawn = drawnAt(view, target)
  if (drawn) {
    drawn.enter(forward)
    return true
  }
  view.dispatch({ selection: { anchor: target }, scrollIntoView: true, userEvent: 'select' })
  return true
}

/**
 * Moves a caret that is under a form or a table to the line below. Keys would change text that nobody
 * sees. Without such a line, the block shows its text, as the other blocks with hidden lines do.
 */
function uncover(view: EditorView) {
  const { state } = view
  if (state.field(userPlace) === 'text') return
  const { head } = state.selection.main
  const block = blocksOf(state).find(
    (block) => block.from <= head && head <= endOf(block) && isConcealed(state, block),
  )
  if (!block) return
  const below = endOf(block) + 1
  const moves = blockAt(state, head) !== undefined && below <= state.doc.length
  view.dispatch({
    selection: { anchor: moves ? below : head },
    userEvent: moves ? UNCOVER : 'select',
  })
}

/** Keeps the text from having the focus while its caret is where nobody sees it. */
export const uncoverCaret = [
  EditorView.domEventHandlers({ focus: (_event, view) => uncover(view) }),
  // An undo can go back to a block, and a block can come over the caret.
  EditorView.updateListener.of(({ view }) => {
    if (!view.hasFocus || view.state.field(userPlace) === 'text') return
    queueMicrotask(() => {
      if (!view.hasFocus) return
      if (view.state.field(userPlace) === 'block') resume(view)
      else uncover(view)
    })
  }),
]

/** Goes into a drawn block, instead of removing the line break beside it and with that the block. */
function deleteIntoBlock(view: EditorView, forward: boolean) {
  const { main, ranges } = view.state.selection
  const line = view.state.doc.lineAt(main.head)
  if (ranges.length > 1 || !main.empty || main.head !== (forward ? line.to : line.from)) return false
  const drawn = drawnAt(view, forward ? line.to + 1 : line.from - 1)
  drawn?.enter(forward)
  return drawn !== undefined
}

export const hiddenLineKeys = Prec.high(
  keymap.of([
    { key: 'ArrowDown', run: enterHiddenLine(true) },
    { key: 'ArrowUp', run: enterHiddenLine(false) },
    // With any other key held too, such as the one that removes a word.
    {
      any: (view, { key }) =>
        (key === 'Backspace' || key === 'Delete') && deleteIntoBlock(view, key === 'Delete'),
    },
  ]),
)
