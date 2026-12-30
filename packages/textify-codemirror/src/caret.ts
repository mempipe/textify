import { type EditorState, StateEffect, StateField, Transaction } from '@codemirror/state'
import { type EditorView, runScopeHandlers } from '@codemirror/view'
import { endOf, noteOf } from './syntax'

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
export const inBlock = StateEffect.define<Cell | null>()

/** The event of a caret that moves only because a block is drawn over it. */
export const UNCOVER = 'select.uncover'

/**
 * Where the user is. A note opens with its caret at the start, which nobody has put there. Only a
 * caret that the user has in the `text` shows Markdown.
 */
export const userPlace = StateField.define<'nowhere' | 'text' | 'block'>({
  create: () => 'nowhere',
  update(value, tr) {
    if (tr.effects.some((effect) => effect.is(inBlock))) return 'block'
    if (tr.isUserEvent(UNCOVER)) return 'nowhere'
    if (!tr.selection) return value
    // An undo sets the caret that its change found. The one that comes with shared text has no event.
    const event = tr.annotation(Transaction.userEvent)
    const undo = event !== undefined && /^(?:undo|redo)\b/.test(event)
    if (value === 'text' ? !undo : event && !undo) return 'text'
    const block = blockAt(tr.state, tr.selection.main.head)
    if (value === 'block') return block ? value : 'text'
    if (value === 'text') {
      const before = blockAt(tr.startState, tr.startState.selection.main.head)
      const isOpen = before && tr.changes.mapPos(before.from) === block?.from
      return block && !isOpen ? 'block' : value
    }
    return tr.selection.eq(tr.startState.selection.map(tr.changes)) ? value : 'text'
  },
})

/** The frontmatter or the table at a place, which can be drawn. */
export function blockAt(state: EditorState, pos: number) {
  const { frontmatter, blocks } = noteOf(state)
  return [frontmatter, ...blocks].find(
    (block) =>
      block &&
      (block === frontmatter || block.kind === 'Table') &&
      block.from <= pos &&
      pos <= endOf(block),
  )
}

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
