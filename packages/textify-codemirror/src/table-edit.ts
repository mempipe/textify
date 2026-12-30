import type { ChangeSpec, EditorState } from '@codemirror/state'
import { replace } from './change'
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
  // A backslash would take the pipe after it as text.
  const cell = before + escaped + (after || (escaped.endsWith('\\') ? ' ' : ''))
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
  return { from, insert: `\n|${'  |'.repeat(columns)}` }
}

export const removeRow = (state: EditorState, { rows }: Grid, row: number): ChangeSpec => ({
  from: state.doc.lineAt(rows[row].from).from - 1,
  to: rows[row].to,
})

/** Swaps a row with the one below it. */
export function swapRows(state: EditorState, { rows }: Grid, upper: number): ChangeSpec {
  const [a, b] = [rows[upper], rows[upper + 1]]
  return [
    { from: a.from, to: a.to, insert: state.sliceDoc(b.from, b.to) },
    { from: b.from, to: b.to, insert: state.sliceDoc(a.from, a.to) },
  ]
}

/** Changes the cells of each line, and gives a line that changes the pipes at its ends. */
function editColumns(
  state: EditorState,
  { rows, delimiter }: Grid,
  edit: (cells: string[], empty: string) => void,
): ChangeSpec {
  return [...rows, delimiter].map((row) => {
    const cells = row.slots.map(({ from, to }) => state.sliceDoc(from, to))
    const before = cells.join('|')
    edit(cells, row === delimiter ? ' --- ' : '  ')
    if (cells.join('|') === before) return []
    return replace(state, row.from, row.to, `|${cells.join('|')}|`)
  })
}

export const addColumn = (state: EditorState, grid: Grid, after: number) =>
  editColumns(state, grid, (cells, empty) => {
    if (after < cells.length) cells.splice(after + 1, 0, empty)
  })

export const removeColumn = (state: EditorState, grid: Grid, column: number) =>
  editColumns(state, grid, (cells) => cells.splice(column, 1))

/** Swaps a column with the one after it. */
export const swapColumns = (state: EditorState, grid: Grid, first: number) =>
  editColumns(state, grid, (cells, empty) => {
    if (first >= cells.length) return
    if (first + 1 === cells.length) cells.push(empty)
    ;[cells[first], cells[first + 1]] = [cells[first + 1], cells[first]]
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
