import type { ChangeSpec, EditorState } from '@codemirror/state'
import { lines, replace } from './change'
import { childOf, childrenOf, endOf, type SyntaxNode } from './syntax'

export type Align = 'left' | 'center' | 'right' | null

/** The text of a cell between its two pipes, with the spaces around it. */
interface Slot {
  from: number
  to: number
}
interface Row {
  from: number
  to: number
  slots: Slot[]
  /** Whether the row has a pipe before its first cell, and after its last. */
  open: boolean
  closed: boolean
}
/** A table's lines. Row 0 is the header. */
export interface Grid {
  from: number
  to: number
  rows: Row[]
  delimiter: Row
  columns: number
}

function readRow(state: EditorState, node: SyntaxNode, marks: number[]): Row {
  const { from } = node
  const to = endOf(node)
  const open = marks[0] === from
  const slots: Slot[] = []
  let start = open ? from + 1 : from
  for (const mark of open ? marks.slice(1) : marks) {
    slots.push({ from: start, to: mark })
    start = mark + 1
  }
  const closed = !state.sliceDoc(start, to).trim()
  if (!closed) slots.push({ from: start, to })
  return { from, to, slots, open, closed }
}

export function readGrid(state: EditorState, table: SyntaxNode): Grid {
  const header = childOf(table, 'TableHeader')!
  const rows = [header, ...childrenOf(table, 'TableRow')].map((row) =>
    readRow(state, row, childrenOf(row, 'CellMark').map(({ from }) => from)),
  )
  const line = childOf(table, 'Delimiters')!
  const marks = Array.from(state.sliceDoc(line.from, line.to).matchAll(/\|/g))
  const delimiter = readRow(state, line, marks.map(({ index }) => line.from + index))
  return { from: table.from, to: endOf(table), rows, delimiter, columns: rows[0].slots.length }
}

export function alignments(state: EditorState, table: SyntaxNode): Align[] {
  const { from, to } = childOf(table, 'Delimiters')!
  const cells = state.sliceDoc(from, to).trim().replace(/^\||\|$/g, '').split('|')
  return cells.map((cell) => {
    const text = cell.trim()
    const right = text.endsWith(':')
    return text.startsWith(':') ? (right ? 'center' : 'left') : right ? 'right' : null
  })
}

/** The Markdown of a cell. A pipe has a backslash only because it is in a table. */
export function cellText(state: EditorState, { rows }: Grid, row: number, column: number) {
  const slot = rows[row]?.slots[column]
  return slot ? state.sliceDoc(slot.from, slot.to).trim().replaceAll('\\|', '|') : ''
}

/** Whether a row has no text, also in the cells that it has too many of, which aren't drawn. */
export const isEmptyRow = (state: EditorState, { rows }: Grid, row: number) =>
  rows[row].slots.every(({ from, to }) => !state.sliceDoc(from, to).trim())

/** The spaces around a cell's text, which stay as they are while it is edited. */
export function cellSpace(state: EditorState, { rows }: Grid, row: number, column: number) {
  const slot = rows[row]?.slots[column]
  const text = slot ? state.sliceDoc(slot.from, slot.to) : ''
  if (!text.trim()) return { before: ' ', after: ' ' }
  return { before: /^\s*/.exec(text)![0], after: /\s*$/.exec(text)![0] }
}

export function setCell(
  state: EditorState,
  { rows }: Grid,
  row: number,
  column: number,
  text: string,
  { before, after } = { before: ' ', after: ' ' },
): ChangeSpec {
  const { slots, open, closed, to } = rows[row]
  const escaped = text.replace(/\s*\n\s*/g, ' ').replace(/(\\*)\|/g, (pipe, marks: string) =>
    marks.length % 2 ? pipe : `\\${pipe}`,
  )
  const written = before + escaped + after
  const cell = written + pipeAfter(written).slice(0, -1)
  const slot = slots[column]
  if (!slot) {
    // The row ends before this column.
    const missing = '  |'.repeat(column - slots.length)
    return { from: to, insert: `${closed ? '' : ' |'}${missing}${cell}|` }
  }
  // Without the pipe at an end, some texts there would change what the line is.
  const first = column === 0 && !open ? '|' : ''
  const last = column === slots.length - 1 && !closed ? '|' : ''
  return replace(state, slot.from, slot.to, first + cell + last)
}

export function addRow({ rows, delimiter, columns }: Grid, after: number): ChangeSpec {
  const from = after === 0 ? delimiter.to : rows[after].to
  return { from, insert: lines(`\n|${'  |'.repeat(columns)}`) }
}

export const removeRow = (state: EditorState, { rows }: Grid, row: number): ChangeSpec => ({
  from: state.doc.lineAt(rows[row].from).from - 1,
  to: rows[row].to,
})

// These change no text that stays, so whoever types in another cell goes on in it.

/** Swaps a row with the one below it, by moving that one up. */
export function swapRows({ doc }: EditorState, { rows }: Grid, upper: number): ChangeSpec {
  const [a, b] = [doc.lineAt(rows[upper].from), doc.lineAt(rows[upper + 1].from)]
  return [
    { from: a.from, insert: lines(`${b.text}\n`) },
    { from: a.to, to: b.to },
  ]
}

/** The pipes that a row doesn't have at its ends. Some texts there would change what the line is. */
const missingEnds = ({ doc }: EditorState, { from, to, open, closed }: Row): ChangeSpec => [
  open ? [] : { from, insert: '|' },
  closed ? [] : { from: to, insert: pipeAfter(doc.sliceString(from, to)) },
]

/** A backslash would take the pipe after it as text. */
const pipeAfter = (text: string) => (text.endsWith('\\') ? ' |' : '|')

const eachLine = (
  state: EditorState,
  { rows, delimiter }: Grid,
  edit: (row: Row) => ChangeSpec[],
): ChangeSpec =>
  [...rows, delimiter].map((row) => {
    const changes = edit(row)
    return changes.length ? [missingEnds(state, row), ...changes] : []
  })

export const addColumn = (state: EditorState, grid: Grid, after: number) =>
  eachLine(state, grid, (row) => {
    const { slots, to } = row
    if (after >= slots.length) return []
    const from = after < 0 ? (slots[0]?.from ?? to) : Math.min(slots[after].to + 1, to)
    return [{ from, insert: row === grid.delimiter ? ' --- |' : '  |' }]
  })

export const removeColumn = (state: EditorState, grid: Grid, column: number) =>
  eachLine(state, grid, ({ slots }) => {
    if (column >= slots.length) return []
    const { from, to } = slots[column]
    // One of its pipes goes too. The only cell of a row leaves both, or the line would end the table.
    if (column) return [{ from: from - 1, to }]
    return [{ from, to: slots.length > 1 ? to + 1 : to }]
  })

/** Swaps a column with the one after it, by moving that one to the left. */
export const swapColumns = (state: EditorState, grid: Grid, first: number) =>
  eachLine(state, grid, ({ slots }) => {
    const [a, b] = slots.slice(first)
    if (!a) return []
    if (!b) return [{ from: a.from, insert: '  |' }]
    const text = state.sliceDoc(b.from, b.to)
    return [
      { from: a.from, insert: text + pipeAfter(text) },
      { from: a.to, to: b.to },
    ]
  })

export function alignColumn(
  state: EditorState,
  { delimiter }: Grid,
  column: number,
  align: Align,
): ChangeSpec {
  const { from, to } = delimiter.slots[column]
  const old = state.sliceDoc(from, to)
  const left = align === 'left' || align === 'center' ? ':' : ''
  const right = align === 'right' || align === 'center' ? ':' : ''
  return replace(state, from, to, old.replace(/:?(-+):?/, `${left}$1${right}`))
}
