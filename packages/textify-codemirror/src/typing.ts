// The Enter, Backspace and paste behavior here is adapted from @codemirror/lang-markdown 6.5.0, to
// read Textify's tree. Its license:
//
// MIT License
//
// Copyright (C) 2018-2021 by Marijn Haverbeke <marijn@haverbeke.berlin> and others
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in
// all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
// THE SOFTWARE.
import {
  type ChangeSpec,
  countColumn,
  EditorSelection,
  EditorState,
  type Line,
  Prec,
  type StateCommand,
  type Text,
} from '@codemirror/state'
import { EditorView, keymap } from '@codemirror/view'
import { lines } from './change'
import { childrenOf, eachChild, isFence, isNewBullet, noteOf, type SyntaxNode } from './syntax'

/** A quote or a list item that the caret is in. Its columns are those of its mark's line. */
interface Level {
  from: number
  to: number
  /** The spaces before a list's mark that no outer level has. */
  before: string
  /** The mark, with a list's number left out, and a task's brackets emptied. */
  type: string
  space: string
  /** Set for a list item. */
  item?: SyntaxNode
  list?: SyntaxNode
  ordered: boolean
}

/** The last line of a quote or item, without the blank lines after what it holds. */
function lastLine(doc: Text, node: SyntaxNode): number {
  const skip = node.kind === 'Quote' ? /^(?:Trivia|Indent)$/ : /^(?:Trivia|Indent|QuoteMark)$/
  const last = node.children?.findLast(({ kind }) => !skip.test(kind))
  return last ? lastLine(doc, last) : doc.lineAt(node.kind === 'Eol' ? node.from : node.to).number
}

/**
 * The quotes and items around a position, from the outside in. None in a fence. `after` also counts
 * one that only blank lines separate from the position.
 */
function levelsAt(state: EditorState, pos: number, after = false): Level[] {
  const { doc } = state
  const number = doc.lineAt(pos).number
  const levels: Level[] = []
  let fenced = false
  function visit(node: SyntaxNode, list?: SyntaxNode) {
    if (node.from >= pos || node.to < pos) return
    if (isFence(node)) fenced = true
    else if (/^(?:Quote|Item)$/.test(node.kind)) {
      if (!after && lastLine(doc, node) < number) return
      const level = readLevel(doc, node, list, levels.at(-1)?.to)
      if (level) levels.push(level)
      eachChild(node, visit)
    } else if (/^(?:List|OrderedList)$/.test(node.kind))
      for (const item of childrenOf(node, 'Item')) visit(item, node)
  }
  for (const block of noteOf(state).blocks) visit(block)
  return fenced ? [] : levels
}

function readLevel(doc: Text, node: SyntaxNode, list?: SyntaxNode, outer = 0): Level | null {
  const line = doc.lineAt(node.from)
  const at = node.from - line.from
  const text = line.text.slice(at)
  if (!list) {
    const [mark, space] = /^>( ?)/.exec(text)!
    return { from: at, to: at + mark.length, before: '', type: '>', space, ordered: false }
  }
  const ordered = list.kind === 'OrderedList'
  const match = ordered
    ? /^\d+([.)])()( *)/.exec(text)
    : /^([-+*])( {1,4}\[[ xX]\])?( +)/.exec(text)
  if (!match) return null
  let [{ length }, type, task = '', space] = match
  // More than four spaces are one, and then indented code.
  if (space.length > 4 || (ordered && space.length === 4)) {
    space = space.slice(0, -4)
    length -= 4
  }
  const before = / *$/.exec(line.text.slice(Math.min(outer, at), at))![0]
  type += task.replace(/x/i, ' ')
  return { from: at - before.length, to: at + length, before, type, space, item: node, list, ordered }
}

/** Whether the caret is after a nested item's mark that has no text yet. */
function startsBullet({ doc }: EditorState, item: SyntaxNode, pos: number) {
  let found = false
  eachChild(item, (child) => {
    if (child.from < pos && isNewBullet(doc, child, item))
      found ||= doc.lineAt(pos).number === lastLine(doc, child)
  })
  return found
}

const numberOf = (doc: Text, item: SyntaxNode) =>
  /^\d+/.exec(doc.sliceString(item.from, item.from + 10))![0]

/** What continues a level on a new line without its mark, up to a width if there is one. */
function blank({ from, to, before, type, space, item }: Level, width?: number, trailing = true) {
  const mark = before + (item ? '' : type)
  if (width !== undefined) return mark.padEnd(width)
  return mark.padEnd(to - from - space.length) + (trailing ? space : '')
}

const marker = (doc: Text, { before, type, space, item, ordered }: Level, add: number) =>
  before + (ordered ? String(+numberOf(doc, item!) + add) : '') + type + space

/** Counts up the items after `item`, as long as their numbers follow each other. */
function renumber(doc: Text, { item, list }: Level, changes: ChangeSpec[], offset = 0) {
  let previous = -1
  for (const next of childrenOf(list!, 'Item')) {
    if (next.from < item!.from) continue
    const text = numberOf(doc, next)
    if (previous >= 0) {
      if (+text !== previous + 1) return
      changes.push({ from: next.from, to: next.from + text.length, insert: String(previous + 2 + offset) })
    }
    previous = +text
  }
}

/** The marks of a blank line between two items. */
function blankLine(levels: Level[], line: Line) {
  let insert = ''
  levels.slice(0, -1).forEach((level, i) => {
    const next = levels[i + 1]
    const width =
      i < levels.length - 2 ? countColumn(line.text, 4, next.from) - insert.length : undefined
    insert += blank(level, width, i < levels.length - 2)
  })
  return insert
}

function hasBlankLines(doc: Text, list: SyntaxNode) {
  const [first, second] = childrenOf(list, 'Item')
  if (!second) return false
  const last = doc.line(lastLine(doc, first))
  return last.number + (/^[\s>]*$/.test(last.text) ? 0 : 1) < doc.lineAt(second.from).number
}

/**
 * Continues the quotes and list items around the caret on a new line. In an empty item, it ends the
 * item instead. Returns false outside them, so bind your own Enter after it.
 */
export const insertNewlineContinueMarkup: StateCommand = ({ state, dispatch }) => {
  if (state.readOnly) return false
  const { doc } = state
  let handled = true
  const changes = state.changeByRange((range) => {
    const pos = range.from
    const line = doc.lineAt(pos)
    const column = pos - line.from
    const levels = range.empty ? levelsAt(state, pos) : []
    while (levels.length && levels.at(-1)!.from > column) levels.pop()
    const inner = levels.at(-1)
    if (!inner || inner.to - inner.space.length > column) {
      handled = false
      return { range }
    }
    if (inner.item && startsBullet(state, inner.item, pos)) {
      // The new item becomes the next one of the list around it.
      const from = line.from + inner.from
      const insert = marker(doc, inner, 1)
      const changes: ChangeSpec[] = [{ from, to: line.to, insert }]
      if (inner.ordered) renumber(doc, inner, changes)
      return { range: EditorSelection.cursor(from + insert.length), changes }
    }
    const outer = levels.at(-2)
    const empty =
      column >= inner.to - inner.space.length && !/\S/.test(line.text.slice(inner.to))
    const above = line.from > 0 ? doc.lineAt(line.from - 1) : null
    if (inner.item && empty) {
      const [first, second] = childrenOf(inner.list!, 'Item')
      const end = (item: SyntaxNode) => doc.line(lastLine(doc, item)).to
      if (end(first) >= pos || (second && end(second) < pos) || (above && !/[^\s>]/.test(above.text))) {
        // Ends the item. In a nested list, the next item of the list around it starts.
        const from = line.from + (outer?.item ? outer.from : (outer?.to ?? 0))
        const insert = outer?.item ? marker(doc, outer, 1) : ''
        const changes: ChangeSpec[] = [{ from, to: pos, insert }]
        if (inner.ordered) renumber(doc, inner, changes, -2)
        if (outer?.ordered) renumber(doc, outer, changes)
        return { range: EditorSelection.cursor(from + insert.length), changes }
      }
      // The second item moves down, which puts blank lines between the items.
      const insert = blankLine(levels, line)
      return {
        range: EditorSelection.cursor(pos + insert.length + 1),
        changes: { from: line.from, insert: lines(`${insert}\n`) },
      }
    }
    if (!inner.item && empty && above) {
      // A second empty line ends the quote.
      const quoted = />\s*$/.exec(above.text)
      if (quoted?.index === inner.from) {
        const changes = state.changes([
          { from: above.from + quoted.index, to: above.to },
          { from: line.from + inner.from, to: line.to },
        ])
        return { range: range.map(changes), changes }
      }
    }
    const changes: ChangeSpec[] = []
    if (inner.ordered) renumber(doc, inner, changes)
    const continued = inner.item !== undefined && inner.item.from < line.from
    let insert = ''
    if (!continued || /^[\s\d.)\-+*>]*/.exec(line.text)![0].length >= inner.to)
      levels.forEach((level, i) => {
        const next = levels[i + 1]
        insert +=
          next || continued
            ? blank(level, next && countColumn(line.text, 4, next.from) - insert.length)
            : marker(doc, level, 1)
      })
    let from = pos
    while (from > line.from && /\s/.test(line.text[from - line.from - 1])) from--
    if (inner.list && hasBlankLines(doc, inner.list))
      insert = `${blankLine(levels, line)}\n${insert}`
    changes.push({ from, to: pos, insert: lines(`\n${insert}`) })
    return { range: EditorSelection.cursor(from + insert.length + 1), changes }
  })
  if (handled) dispatch(state.update(changes, { scrollIntoView: true, userEvent: 'input' }))
  return handled
}

/**
 * Removes the mark before the caret. An item's mark first becomes spaces, so that the line stays in
 * the item above. Returns false when there is no mark.
 */
const deleteMarkupBackward: StateCommand = ({ state, dispatch }) => {
  if (state.readOnly) return false
  const { doc } = state
  let handled = true
  const changes = state.changeByRange((range) => {
    const pos = range.from
    const line = doc.lineAt(pos)
    const column = pos - line.from
    const inner = range.empty ? levelsAt(state, pos, true).at(-1) : undefined
    if (inner) {
      const { from, to, space, item, list } = inner
      const end = to - space.length + (space ? 1 : 0)
      if (column > end && !/\S/.test(line.text.slice(end, column)))
        return {
          range: EditorSelection.cursor(line.from + end),
          changes: { from: line.from + end, to: pos },
        }
      if (
        column === end &&
        (!item || line.from <= item.from || !/\S/.test(line.text.slice(0, to)))
      ) {
        const start = line.from + from
        if (item && list!.from < item.from && /\S/.test(line.text.slice(from, to))) {
          const insert = blank(inner, countColumn(line.text, 4, to) - countColumn(line.text, 4, from))
          return {
            range: EditorSelection.cursor(start + insert.length),
            changes: { from: start, to: line.from + to, insert },
          }
        }
        if (start < pos)
          return { range: EditorSelection.cursor(start), changes: { from: start, to: pos } }
      }
    }
    handled = false
    return { range }
  })
  if (handled) dispatch(state.update(changes, { scrollIntoView: true, userEvent: 'delete' }))
  return handled
}

/** Whether a selection is only words, so that it can become the text of a link. */
function isPlainText(state: EditorState, from: number, to: number) {
  let found = false
  function visit(node: SyntaxNode) {
    if (node.from > from || node.to < to || node.language !== 'markdown') return
    if (/^(?:Link|Image|CodeSpan|Definition)$/.test(node.kind)) return
    const inside = (node.children ?? []).filter((child) => child.to > from && child.from < to)
    if (inside.length && inside.every(({ kind }) => /^(?:Text|Eol)$/.test(kind))) found = true
    else eachChild(node, visit)
  }
  noteOf(state).blocks.forEach(visit)
  return found
}

const pasteLink = EditorView.domEventHandlers({
  paste(event, view) {
    const { from, to, empty } = view.state.selection.main
    const text = event.clipboardData?.getData('text/plain')
    if (view.state.readOnly || empty || !text || !/^(?:https?:\/\/|mailto:|xmpp:|www\.)\S*$/.test(text)) return false
    if (!isPlainText(view.state, from, to)) return false
    const address = text.startsWith('www.') ? `https://${text}` : text
    // A bracket in the address could end the link.
    const url = /[()]/.test(address) ? `<${address}>` : address
    view.dispatch({
      changes: [
        { from, insert: '[' },
        { from: to, insert: `](${url})` },
      ],
      userEvent: 'input.paste',
      scrollIntoView: true,
    })
    return true
  },
})

export const typing = [
  Prec.high(
    keymap.of([
      { key: 'Enter', run: insertNewlineContinueMarkup },
      { key: 'Backspace', run: deleteMarkupBackward },
    ]),
  ),
  pasteLink,
  // For CodeMirror's own command that makes the selection a comment.
  EditorState.languageData.of(() => [{ commentTokens: { block: { open: '<!--', close: '-->' } } }]),
]
