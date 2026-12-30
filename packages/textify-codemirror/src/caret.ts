import { type EditorState, Facet, StateEffect, StateField, Transaction } from '@codemirror/state'
import { type EditorView, runScopeHandlers } from '@codemirror/view'
import { childOf, endOf, isFence, linesOf, noteOf, type SyntaxNode } from './syntax'

export type TableMode = 'rendered' | 'source'

export const tableMode = Facet.define<TableMode, TableMode>({
  combine: (values) => values[0] ?? 'rendered',
})

/** A cell, in the table that starts at `table`. Row 0 is the header. */
export interface Cell {
  table: number
  row: number
  column: number
}

/**
 * Says that the user is in a drawn block, and in which cell if it is a table. The note's caret goes
 * along, so that undo comes back to there, and the block stays drawn over it.
 */
export const inBlock = StateEffect.define<Cell | null>({
  map: (cell, changes) => cell && { ...cell, table: changes.mapPos(cell.table, 1) },
})

/** Where the user is in a block, as places in the text. */
export interface Place {
  /** The start of the line. */
  line: number
  /** Where the header of the cell's column is. */
  header: number | null
}

/**
 * Says with an undo or a redo that its change was in a block, and moves along with the changes of
 * others. The caret that the history brings back isn't enough. After a redo it can be from another
 * change, and cells that a row doesn't have all end at one place.
 */
export const backInBlock = StateEffect.define<{
  /** Where this one goes, and where the next in the other direction goes. */
  to: Place | null
  back: Place | null
}>({
  map({ to, back }, changes) {
    // The history takes these for places before the undo, where the text can be shorter. What is
    // typed is after both, so then they are the same.
    const move = (pos: number) => changes.mapPos(Math.min(pos, changes.length), 1)
    const follow = (place: Place | null) =>
      place && {
        line: move(place.line),
        header: place.header === null ? null : move(place.header),
      }
    return { to: follow(to), back: follow(back) }
  },
})

/** The event of a caret that moves only because a block is drawn over it. */
export const UNCOVER = 'select.uncover'

/**
 * Where the user is. A note opens with its caret at the start, which nobody has put there. Only a
 * caret that the user has in the `text` shows Markdown.
 */
export const userPlace = StateField.define<'nowhere' | 'text' | 'block'>({
  create: () => 'nowhere',
  update(value, tr) {
    const isIn = (pos: number) => blockAt(tr.state, pos) !== undefined
    for (const effect of tr.effects) {
      if (effect.is(inBlock)) return isIn(tr.newSelection.main.head) ? 'block' : 'text'
      // Its table may not be drawn any more, so its text shows.
      if (effect.is(backInBlock))
        return effect.value.to && isIn(effect.value.to.line) ? 'block' : 'text'
    }
    if (tr.isUserEvent(UNCOVER)) return 'nowhere'
    if (!tr.selection || value === 'text') return value
    const event = tr.annotation(Transaction.userEvent)
    // The undo that comes with shared text has no event, and sets the caret that its change found.
    if (value === 'block') return !event && isIn(tr.selection.main.head) ? value : 'text'
    const moves = !tr.selection.eq(tr.startState.selection.map(tr.changes))
    return moves || (event && !/^(?:undo|redo)\b/.test(event)) ? 'text' : value
  },
})

/** The blocks that no other holds, with the frontmatter. */
export function blocksOf(state: EditorState) {
  const { frontmatter, blocks } = noteOf(state)
  return frontmatter ? [frontmatter, ...blocks] : blocks
}

/**
 * Whether a block that no other holds hides lines while the caret is outside it: frontmatter, a
 * fence, an underlined heading or a table.
 */
export function canHide(state: EditorState, block: SyntaxNode) {
  if (block.kind === 'Table')
    return (
      state.facet(tableMode) === 'rendered' &&
      // An indented table starts after the start of its line, where a click wouldn't find it.
      state.doc.lineAt(block.from).from === block.from
    )
  if (isFence(block)) {
    const { first, last } = linesOf(state.doc, block)
    // An open fence and an empty one keep their marks.
    return childOf(block.children!.at(-1)!, 'EndFence') !== undefined && last - first >= 2
  }
  return block.kind === 'SetextHeading' || block.kind === 'Frontmatter'
}

/** The frontmatter or the table at a place, if it is drawn while the caret is outside it. */
export const blockAt = (state: EditorState, pos: number) =>
  blocksOf(state).find(
    (block) =>
      (block.kind === 'Frontmatter' || block.kind === 'Table') &&
      block.from <= pos &&
      pos <= endOf(block) &&
      canHide(state, block),
  )

/** What a drawn block does when the user comes to it. */
interface DrawnBlock {
  /** With an arrow key from the line above, or from the line below. */
  enter(forward: boolean): void
  /** With an undo. The note's caret is where its change was. */
  resume(): void
}
export const drawnBlocks = new WeakMap<Element, DrawnBlock>()

export function drawnAt(view: EditorView, pos: number) {
  const block = blockAt(view.state, pos)
  const node = Array.from(view.contentDOM.children).find(
    (node) => drawnBlocks.has(node) && view.posAtDOM(node) === block?.from,
  )
  return node && drawnBlocks.get(node)
}

/**
 * Goes on after a drawn block or before it: into the block that is drawn there, or with the caret on
 * the line. Returns whether there is one.
 */
export function leave(view: EditorView, node: HTMLElement, forward: boolean) {
  const block = blockAt(view.state, view.posAtDOM(node))!
  const anchor = forward ? endOf(block) + 1 : block.from - 1
  if (anchor < 0 || anchor > view.state.doc.length) return false
  const next = drawnAt(view, anchor)
  if (next) next.enter(forward)
  else {
    view.dispatch({ selection: { anchor }, scrollIntoView: true, userEvent: 'select' })
    view.focus()
  }
  return true
}

/** Puts the focus where the note's caret is, after an undo. */
export function resume(view: EditorView) {
  const { head } = view.state.selection.main
  const drawn = view.state.field(userPlace) === 'block' && drawnAt(view, head)
  if (drawn) drawn.resume()
  else view.focus()
}

/**
 * Gives undo and save to the note, which knows what was typed in a field. Returns whether the event
 * was one of them.
 */
export function noteKeys(view: EditorView, event: KeyboardEvent) {
  if (!(event.metaKey || event.ctrlKey) || !/^[zys]$/i.test(event.key)) return false
  const { doc } = view.state
  if (runScopeHandlers(view, event, 'editor')) event.preventDefault()
  if (view.state.doc !== doc) resume(view)
  return true
}
