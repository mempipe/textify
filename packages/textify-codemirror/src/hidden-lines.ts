import {
  EditorState,
  Prec,
  type Range,
  StateEffect,
  StateField,
  type Transaction,
} from '@codemirror/state'
import { Decoration, type DecorationSet, EditorView, keymap } from '@codemirror/view'
import { lines } from './change'
import type { MarkdownHost } from './host'
import {
  blockAt,
  blocksOf,
  canHide,
  drawnAt,
  inBlock,
  resume,
  UNCOVER,
  userPlace,
} from './caret'
import { propertiesWidget } from './properties-form'
import { endOf, type SyntaxNode } from './syntax'
import { activeCell, tableWidget } from './table'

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

/** Whether a block that no other holds has hidden lines now. */
export const isConcealed = (
  state: EditorState,
  block: SyntaxNode,
  touches = lineTouches(state),
) => canHide(state, block) && !touches(block.from, endOf(block))

/** The block with hidden lines at a place. */
const concealedAt = (state: EditorState, pos: number) =>
  blocksOf(state).find(
    (block) => block.from <= pos && pos <= endOf(block) && isConcealed(state, block),
  )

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
      tr.state.field(activeCell) !== tr.startState.field(activeCell)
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
    const block = concealedAt(state, probe)
    if (!block) continue
    const inside = block.from <= head && head <= endOf(block)
    if (inside || (block.kind === 'SetextHeading' && forward)) return null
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
  const block = concealedAt(state, head)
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

/**
 * Keeps a block whole when a deletion beside its hidden lines would join text to it. A key goes into
 * the block instead. A selection goes, and leaves an empty line below a table.
 */
export const keepBlocks = EditorState.transactionFilter.of((tr) => {
  // Dragging text away deletes it too.
  if (!tr.isUserEvent('delete') && !tr.isUserEvent('move.drop')) return tr
  const { startState: state, changes } = tr
  const { doc } = state
  /** Whether the block is another one afterwards, or a drawn one gets the caret. */
  const harms = (block: SyntaxNode) => {
    const from = changes.mapPos(block.from, 1)
    const to = changes.mapPos(endOf(block), -1)
    const next = blocksOf(tr.state).find((next) => next.from === from)
    if (next?.kind !== block.kind || endOf(next) !== to || !canHide(tr.state, next)) return true
    const { head } = tr.newSelection.main
    return from <= head && head <= to && blockAt(state, block.from) !== undefined
  }
  const found: { block: SyntaxNode; above: boolean; selected: boolean }[] = []
  changes.iterChangedRanges((from, to) => {
    if (doc.lineAt(from).number === doc.lineAt(to).number) return
    // Blank lines between the two can be what keeps other text out of the block.
    let [start, end] = [from, to]
    while (/\s/.test(doc.sliceString(start - 1, start))) start--
    while (/\s/.test(doc.sliceString(end, end + 1))) end++
    const block = blocksOf(state).find(
      (block) =>
        block.from <= end && start <= endOf(block) && isConcealed(state, block) && harms(block),
    )
    const selected = state.selection.ranges.some(
      (range) => !range.empty && range.from < to && from < range.to,
    )
    if (block) found.push({ block, above: endOf(block) <= from, selected })
  })
  if (!found.length) return tr
  const key = found.find(({ selected }) => !selected)
  if (!key) {
    const above = new Set(found.filter(({ above }) => above).map(({ block }) => endOf(block)))
    const breaks = [...above].map((end) => ({
      from: changes.mapPos(end, -1),
      insert: lines('\n'),
    }))
    return [tr, { changes: breaks, sequential: true }]
  }
  const target = key.above ? endOf(key.block) : key.block.from
  const place = blockAt(state, target) ? { effects: inBlock.of(null) } : { userEvent: 'select' }
  return { selection: { anchor: target }, scrollIntoView: true, ...place }
})

export const hiddenLineKeys = Prec.high(
  keymap.of([
    { key: 'ArrowDown', run: enterHiddenLine(true) },
    { key: 'ArrowUp', run: enterHiddenLine(false) },
  ]),
)
