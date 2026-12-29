import type { EditorState } from '@codemirror/state'
import { type EditorView, WidgetType } from '@codemirror/view'
import { autolinkAddress } from './decode'
import type { MarkdownHost } from './host'
import { follow, linkLook, linkParts, type Look, wikiLook, wikiParts } from './links'
import { holdPosition } from './scroll'
import { childOf, childrenOf, noteOf, type SyntaxNode } from './syntax'

type Align = 'left' | 'center' | 'right' | null

/** The cells of a table, with as many in each row as the header has. */
function readTable(state: EditorState, table: SyntaxNode) {
  const header = childrenOf(childOf(table, 'TableHeader')!, 'Cell')
  const { from, to } = childOf(table, 'Delimiters')!
  const align = state
    .sliceDoc(from, to)
    .trim()
    .replace(/^\||\|$/g, '')
    .split('|')
    .map((column): Align => {
      const left = column.trim().startsWith(':')
      const right = column.trim().endsWith(':')
      return left && right ? 'center' : right ? 'right' : left ? 'left' : null
    })
  const rows = childrenOf(table, 'TableRow').map((row) => {
    const cells = childrenOf(row, 'Cell')
    return header.map((_, column) => cells.at(column))
  })
  return { header, rows, align }
}

interface Segment extends Partial<Look> {
  text: string
}

/** The formatted text of a cell. A widget has no decorations, so it brings its own look. */
function segmentsOf(state: EditorState, host: MarkdownHost, cell: SyntaxNode) {
  const segments: Segment[] = []
  function read(node: SyntaxNode, outer: Look, from = node.from, to = node.to) {
    const push = (start: number, end: number, look = outer) => {
      if (start < end) segments.push({ text: state.sliceDoc(start, end), ...look })
    }
    const inside = (className: string, attributes = outer.attributes): Look => ({
      className: [outer.className, className].filter(Boolean).join(' '),
      attributes,
    })
    for (const child of node.children ?? []) {
      if (child.from < from || child.to > to) continue
      switch (child.kind) {
        case 'EmphasisMark':
        case 'CodeMark':
        case 'StrikeMark':
          break
        case 'Emphasis':
          read(child, inside('md-em'))
          break
        case 'Strong':
          read(child, inside('md-strong'))
          break
        case 'Strikethrough':
          if (isStruck(child)) read(child, inside('md-strike'))
          else push(child.from, child.to)
          break
        case 'CodeSpan':
          read(child, inside('md-code'))
          break
        case 'Escape':
          push(child.from + 1, child.to)
          break
        case 'Html':
          push(child.from, child.to, inside('md-html'))
          break
        case 'Link': {
          const { textFrom, textTo, url } = linkParts(state, child)
          if (url === undefined) {
            push(child.from, textFrom)
            read(child, outer, textFrom, textTo)
            push(textTo, child.to)
          } else {
            const look = linkLook(host, url)
            read(child, inside(look.className, look.attributes ?? outer.attributes), textFrom, textTo)
          }
          break
        }
        case 'Autolink': {
          const { from, to } = childOf(child, 'Url')!
          const look = linkLook(host, autolinkAddress(state.sliceDoc(from, to)))
          push(from, to, inside(look.className, look.attributes ?? outer.attributes))
          break
        }
        case 'WikiLink': {
          const parts = wikiParts(state, child)
          if (parts) {
            const look = wikiLook(state, host, parts)
            push(parts.shownFrom, parts.shownTo, inside(look.className, look.attributes))
          } else push(child.from, child.to)
          break
        }
        default:
          push(child.from, child.to)
      }
    }
  }
  read(cell, { className: '' })
  return segments
}

/** `~one tilde~` is strikethrough for GitHub, and often only a tilde to who wrote it. */
export const isStruck = (node: SyntaxNode) => {
  const { from, to } = childOf(node, 'StrikeMark')!
  return to - from === 2
}

export class TableWidget extends WidgetType {
  private readonly look: string
  constructor(
    readonly header: readonly Segment[][],
    readonly rows: readonly Segment[][][],
    readonly align: readonly Align[],
    readonly host: MarkdownHost,
  ) {
    super()
    this.look = JSON.stringify([header, rows, align])
  }
  eq(other: TableWidget) {
    return this.look === other.look
  }
  get estimatedHeight() {
    return (this.rows.length + 1) * 33 + 12
  }
  toDOM(view: EditorView) {
    const wrap = document.createElement('div')
    wrap.className = 'md-table-wrap'
    const table = wrap.appendChild(document.createElement('table'))
    table.className = 'md-table'
    const addRow = (parent: HTMLElement, cells: Segment[][], row: number, tag: 'th' | 'td') => {
      const tr = parent.appendChild(document.createElement('tr'))
      cells.forEach((segments, column) => {
        const cell = tr.appendChild(document.createElement(tag))
        cell.dataset.row = String(row)
        cell.dataset.column = String(column)
        const align = this.align[column]
        if (align) cell.style.textAlign = align
        for (const { text, className, attributes } of segments) {
          if (!className) {
            cell.append(text)
            continue
          }
          const span = cell.appendChild(document.createElement('span'))
          span.className = className
          for (const [name, value] of Object.entries(attributes ?? {}))
            span.setAttribute(name, value)
          span.textContent = text
        }
      })
    }
    addRow(table.appendChild(document.createElement('thead')), [...this.header], -1, 'th')
    const body = table.appendChild(document.createElement('tbody'))
    this.rows.forEach((cells, row) => addRow(body, cells, row, 'td'))
    wrap.addEventListener('mousedown', (event) => {
      if (event.button === 0 && !event.altKey && follow(view, this.host, event.target)) {
        event.preventDefault()
        return
      }
      // A press on the table's own scrollbar scrolls it.
      const scrollbar = wrap.offsetHeight - wrap.clientHeight
      if (
        event.target === wrap &&
        scrollbar > 0 &&
        event.clientY >= wrap.getBoundingClientRect().bottom - scrollbar
      )
        return
      event.preventDefault()
      const cell = (event.target as HTMLElement).closest<HTMLElement>('[data-row]')
      // An edit above a widget that is kept can have moved it, so ask where it is now.
      const anchor = cellPosition(view.state, view.posAtDOM(wrap), cell?.dataset)
      // Lines of Markdown are lower than drawn rows, so keep the clicked row under the pointer.
      const top = (cell ?? wrap).getBoundingClientRect().top
      view.dispatch({ selection: { anchor }, userEvent: 'select.pointer' })
      view.focus()
      holdPosition(view, anchor, (coords) => coords.top - top)
    })
    return wrap
  }
  ignoreEvent() {
    return true
  }
}

function cellPosition(state: EditorState, pos: number, { row = '-1', column = '0' }: DOMStringMap = {}) {
  const table = noteOf(state).blocks.find(({ kind, from }) => kind === 'Table' && from === pos)
  if (!table) return pos
  const { header, rows } = readTable(state, table)
  return ((row === '-1' ? header : rows[+row])?.[+column] ?? table).from
}

export function tableWidget(state: EditorState, host: MarkdownHost, table: SyntaxNode) {
  const { header, rows, align } = readTable(state, table)
  const read = (cells: readonly (SyntaxNode | undefined)[]) =>
    cells.map((cell) => (cell ? segmentsOf(state, host, cell) : []))
  return new TableWidget(read(header), rows.map(read), align, host)
}
