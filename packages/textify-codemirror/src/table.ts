import { isolateHistory } from '@codemirror/commands'
import {
  type ChangeSpec,
  type EditorState,
  MapMode,
  StateEffect,
  StateField,
  Transaction,
} from '@codemirror/state'
import { type EditorView, WidgetType } from '@codemirror/view'
import { autolinkAddress } from './decode'
import {
  actionLine,
  atEdge,
  button,
  element,
  entrances,
  hasRoom,
  isFocused,
  isToolbarKey,
  leave,
  noteKeys,
  onLeave,
  textField,
} from './fields'
import type { MarkdownHost } from './host'
import { follow, linkLook, linkParts, type Look, wikiLook, wikiParts } from './links'
import { childOf, childrenOf, noteOf, type SyntaxNode } from './syntax'
import {
  addColumn,
  addRow,
  type Align,
  alignColumn,
  alignments,
  cellSpace,
  cellText,
  type Grid,
  readGrid,
  removeColumn,
  removeRow,
  setCell,
  swapColumns,
  swapRows,
} from './table-edit'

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

/** The cell that is being edited, in the table that starts at `table`. Row 0 is the header. */
interface ActiveCell {
  table: number
  row: number
  column: number
  /** What to select in the cell, once, when it is entered. */
  select: 'all' | 'start' | 'end'
}

const setActive = StateEffect.define<ActiveCell | null>()

const tableAt = (state: EditorState, pos: number) =>
  noteOf(state).blocks.find(({ kind, from }) => kind === 'Table' && from === pos)

/** Follows the cell that is being edited through each change, also when a row above it is new. */
export const activeCell = StateField.define<ActiveCell | null>({
  create: () => null,
  update(value, tr) {
    for (const effect of tr.effects) if (effect.is(setActive)) return effect.value
    if (!value || tr.reconfigured) return null
    if (tr.selection && !tr.isUserEvent('undo') && !tr.isUserEvent('redo')) return null
    if (!tr.docChanged) return value
    const before = tableAt(tr.startState, value.table)
    const row = before && readGrid(tr.startState, before).rows[value.row]
    if (!row) return null
    const start = row.slots[value.column]?.from ?? row.from
    const pos = tr.changes.mapPos(start, -1, MapMode.TrackDel)
    const table = noteOf(tr.state).blocks.find(
      ({ kind, from, to }) => kind === 'Table' && pos !== null && from <= pos && pos < to,
    )
    if (!table) return null
    const { rows, columns } = readGrid(tr.state, table)
    const line = rows.findIndex(({ from, to }) => from <= pos! && pos! <= to)
    if (line < 0) return null
    const column = row.slots[value.column]
      ? rows[line].slots.findIndex(({ to }) => pos! <= to)
      : value.column
    if (column < 0 || column >= columns) return null
    return { ...value, table: table.from, row: line, column }
  },
})

const keyOf = (segments: Segment[], align: Align) => JSON.stringify([segments, align])

const tables = new WeakMap<HTMLElement, DrawnTable>()
/** The cells whose `select` was done. */
const entered = new WeakSet<ActiveCell>()

export class TableWidget extends WidgetType {
  private readonly look: string
  constructor(
    /** The cells of each row, from the header down. */
    readonly rows: readonly Segment[][][],
    readonly align: readonly Align[],
    readonly host: MarkdownHost,
    readonly active: ActiveCell | null = null,
    /** The Markdown of the active cell. */
    readonly text = '',
    readonly room = false,
  ) {
    super()
    this.look = JSON.stringify([rows, align, text, room])
  }
  eq(other: TableWidget) {
    return this.look === other.look && this.active === other.active
  }
  get estimatedHeight() {
    return this.rows.length * 34 + 12
  }
  toDOM(view: EditorView) {
    const table = new DrawnTable(view)
    table.show(this)
    tables.set(table.dom, table)
    return table.dom
  }
  updateDOM(dom: HTMLElement) {
    const table = tables.get(dom)
    // CodeMirror can offer the element of another table, which can be the one in use.
    if (!table || (isFocused(dom) && !this.active)) return false
    table.show(this)
    return true
  }
  ignoreEvent() {
    return true
  }
}

class DrawnTable {
  readonly dom = document.createElement('div')
  private readonly scroller: HTMLElement
  private readonly table: HTMLTableElement
  private readonly actions: ReturnType<DrawnTable['actionsOf']>
  private cells: { dom: HTMLTableCellElement; key: string }[][] = []
  private host!: MarkdownHost
  private active: ActiveCell | null = null
  private field?: ReturnType<typeof textField>
  private space = { before: ' ', after: ' ' }

  constructor(readonly view: EditorView) {
    this.dom.className = 'md-table-wrap'
    this.scroller = element(this.dom, 'div', 'md-table-scroll')
    this.table = element(this.scroller, 'table', 'md-table')
    this.actions = this.actionsOf()
    this.dom.addEventListener('mousedown', (event) => this.mousedown(event))
    this.dom.addEventListener('keydown', (event) => this.keydown(event))
    onLeave(this.dom, () => {
      if (this.active) view.dispatch({ effects: setActive.of(null) })
    })
    entrances.set(this.dom, (forward) => this.enter(forward ? 0 : this.cells.length - 1, 0, 'end'))
  }

  show({ rows, align, host, active, text, room }: TableWidget) {
    const focused = this.field && isFocused(this.field.area)
    const { active: old } = this
    this.host = host
    this.active = active
    this.dom.classList.toggle('md-room', room)
    const same =
      rows.length === this.cells.length && rows[0].length === this.cells[0].length
    if (!same) this.build(rows)
    const moved = !same || active?.row !== old?.row || active?.column !== old?.column
    if (moved) this.field = undefined
    rows.forEach((segments, row) =>
      segments.forEach((cell, column) => {
        const drawn = this.cells[row][column]
        const editing = active?.row === row && active.column === column
        const key = editing ? 'editing' : keyOf(cell, align[column])
        drawn.dom.classList.toggle('md-active', editing)
        this.cells[0][column].dom.classList.toggle('md-active-column', active?.column === column)
        if (drawn.key === key && !(editing && moved)) return
        drawn.key = key
        drawn.dom.dataset.align = align[column] ?? ''
        drawn.dom.replaceChildren()
        if (editing) this.edit(drawn.dom, row, column)
        else draw(drawn.dom, cell)
      }),
    )
    this.actions.show(active, rows.length, align)
    if (!active) return
    this.cells[active.row][active.column].dom.dataset.align = align[active.column] ?? ''
    this.field!.show(text)
    if (!entered.has(active)) this.focus(active)
    else if (focused && moved) this.field!.area.focus()
  }

  private build(rows: TableWidget['rows']) {
    this.table.replaceChildren()
    const head = element(this.table, 'thead')
    const body = element(this.table, 'tbody')
    this.cells = rows.map((cells, row) => {
      const tr = element(row ? body : head, 'tr')
      return cells.map((_, column) => {
        const dom = element(tr, row ? 'td' : 'th')
        if (!row) dom.scope = 'col'
        dom.dataset.row = String(row)
        dom.dataset.column = String(column)
        return { dom, key: '' }
      })
    })
  }

  private edit(cell: HTMLElement, row: number, column: number) {
    const { view } = this
    this.space = cellSpace(view.state, this.grid, row, column)
    this.field = textField(cell, false, (text) => {
      const { active } = this
      if (!active) return
      const changes = setCell(view.state, this.grid, active.row, active.column, text, this.space)
      view.dispatch({ changes, userEvent: 'input.type.table' })
    })
    const name = this.cells[0][column].dom.textContent || `Column ${column + 1}`
    this.field.area.readOnly = view.state.readOnly
    this.field.area.setAttribute('aria-label', row ? `${name}, row ${row}` : `Name of ${name}`)
  }

  private focus(active: ActiveCell) {
    const { area } = this.field!
    const focus = () => {
      if (this.field?.area !== area || !area.isConnected) return
      entered.add(active)
      area.focus()
      const { length } = area.value
      area.setSelectionRange(active.select === 'end' ? length : 0, active.select === 'start' ? 0 : length)
    }
    // CodeMirror adds a new element to the page after this.
    if (area.isConnected) focus()
    else queueMicrotask(focus)
  }

  private get node() {
    // An edit above a widget that is kept can have moved it, so ask where it is now.
    return tableAt(this.view.state, this.view.posAtDOM(this.dom))!
  }

  private get grid() {
    return readGrid(this.view.state, this.node)
  }

  private enter(row: number, column: number, select: ActiveCell['select']) {
    const table = this.view.posAtDOM(this.dom)
    this.view.dispatch({ effects: setActive.of({ table, row, column, select }) })
  }

  /** Changes rows or columns, and goes on in the given cell. */
  private change(edit: (grid: Grid) => ChangeSpec, row: number, column: number) {
    const { view, node } = this
    if (view.state.readOnly) return
    const inActions = isFocused(this.actions.line)
    view.dispatch({
      changes: edit(readGrid(view.state, node)),
      effects: setActive.of({ table: node.from, row, column, select: 'end' }),
      annotations: [Transaction.userEvent.of('input.table'), isolateHistory.of('full')],
    })
    // A key that pressed a button can press it again, unless that was the last time.
    if (inActions) this.actions.focus()
  }

  private openText() {
    const { view, active } = this
    const slot = active && this.grid.rows[active.row].slots[active.column]
    const anchor = slot?.from ?? this.node.from
    view.dispatch({ selection: { anchor }, scrollIntoView: true, userEvent: 'select' })
    view.focus()
  }

  private actionsOf() {
    const { line, group, enter } = actionLine(this.dom, 'Table')
    const act = (parent: HTMLElement, text: string, label: string, run: (at: ActiveCell) => void) =>
      button(parent, text, label, () => this.active && run(this.active))
    const rows = group('Row')
    const up = act(rows, '↑', 'Move row up', ({ row, column }) =>
      this.change((grid) => swapRows(this.view.state, grid, row - 1), row - 1, column),
    )
    const down = act(rows, '↓', 'Move row down', ({ row, column }) =>
      this.change((grid) => swapRows(this.view.state, grid, row), row + 1, column),
    )
    act(rows, '+', 'Add row below', ({ row, column }) =>
      this.change((grid) => addRow(grid, row), row + 1, column),
    )
    const removeRowButton = act(rows, '×', 'Remove row', ({ row, column }) =>
      this.change(
        (grid) => removeRow(this.view.state, grid, row),
        Math.min(row, this.cells.length - 2),
        column,
      ),
    )
    const columns = group('Column')
    const left = act(columns, '←', 'Move column left', ({ row, column }) =>
      this.change((grid) => swapColumns(this.view.state, grid, column - 1), row, column - 1),
    )
    const right = act(columns, '→', 'Move column right', ({ row, column }) =>
      this.change((grid) => swapColumns(this.view.state, grid, column), row, column + 1),
    )
    act(columns, '+', 'Add column after', ({ row, column }) =>
      this.change((grid) => addColumn(this.view.state, grid, column), row, column + 1),
    )
    const removeColumnButton = act(columns, '×', 'Remove column', ({ row, column }) =>
      this.change(
        (grid) => removeColumn(this.view.state, grid, column),
        row,
        Math.min(column, this.cells[0].length - 2),
      ),
    )
    const aligns = (['left', 'center', 'right'] as const).map((align) => {
      const node = act(columns, '', `Align ${align}`, ({ row, column }) => {
        const next = node.getAttribute('aria-pressed') === 'true' ? null : align
        this.change((grid) => alignColumn(this.view.state, grid, column, next), row, column)
      })
      node.className = 'md-align'
      node.dataset.align = align
      return node
    })
    button(line, 'Edit as text', '', () => this.openText()).className = 'md-action-text'
    return {
      line,
      enter,
      focus: () => line.querySelector<HTMLElement>('button:focus') ?? this.field?.area.focus(),
      show: (active: ActiveCell | null, count: number, align: readonly Align[]) => {
        line.hidden = !active
        if (!active) return
        const { row, column } = active
        rows.hidden = columns.hidden = this.view.state.readOnly
        up.disabled = row < 2
        down.disabled = row === 0 || row === count - 1
        removeRowButton.disabled = row === 0
        left.disabled = column === 0
        right.disabled = column === align.length - 1
        removeColumnButton.disabled = align.length === 1
        for (const node of aligns)
          node.setAttribute('aria-pressed', String(node.dataset.align === align[column]))
      },
    }
  }

  private mousedown(event: MouseEvent) {
    const target = event.target as HTMLElement
    if (event.button !== 0 || this.actions.line.contains(target)) return
    if (this.field?.area === target) return
    if (!event.altKey && follow(this.view, this.host, target)) {
      event.preventDefault()
      return
    }
    // A press on the table's own scrollbar scrolls it.
    const scrollbar = this.scroller.offsetHeight - this.scroller.clientHeight
    const bottom = this.scroller.getBoundingClientRect().bottom - scrollbar
    if (target === this.scroller && scrollbar > 0 && event.clientY >= bottom) return
    event.preventDefault()
    const { row, column } = target.closest<HTMLElement>('[data-row]')?.dataset ?? {}
    if (row) this.enter(+row, +column!, 'end')
  }

  private keydown(event: KeyboardEvent) {
    const { view, active } = this
    if (!active || event.isComposing) return
    if (noteKeys(view, event)) {
      // Undoing can take the cell away, or show the text instead of the table.
      if (!this.dom.isConnected || !this.active) view.focus()
      return
    }
    const { row, column } = active
    const rows = this.cells.length
    const columns = this.cells[0].length
    const at = row * columns + column
    const last = rows * columns - 1
    const { key } = event
    const out = (forward: boolean) => leave(view, this.grid, forward, [setActive.of(null)])
    /** Goes to a cell in reading order, or out of the table. */
    const go = (index: number, select: ActiveCell['select']) => {
      if (index < 0 || index > last) return out(index > 0)
      this.enter(Math.floor(index / columns), index % columns, select)
      return true
    }
    let done = false
    if (key === 'Escape') {
      done = true
      if (!out(true)) {
        view.focus()
        view.dispatch({ effects: setActive.of(null) })
      }
    } else if (event.target !== this.field?.area) return
    else if (isToolbarKey(event) || (key === 'Tab' && !event.shiftKey && at === last)) {
      done = true
      this.actions.enter()
    } else if (event.altKey || event.metaKey || event.ctrlKey) return
    else if (key === 'Tab') done = go(at + (event.shiftKey ? -1 : 1), 'all')
    else if (key === 'Enter') {
      done = true
      this.nextRow(row, column)
    } else if (/^Arrow/.test(key) && !event.shiftKey && atEdge(event.target as Element, key))
      done =
        key === 'ArrowUp'
          ? row > 0
            ? go(at - columns, 'end')
            : out(false)
          : key === 'ArrowDown'
            ? row < rows - 1
              ? go(at + columns, 'end')
              : out(true)
            : key === 'ArrowLeft'
              ? go(at - 1, 'end')
              : go(at + 1, 'start')
    if (done) event.preventDefault()
  }

  /** Goes to the row below. Below the last there is a new one, and an empty last row is removed. */
  private nextRow(row: number, column: number) {
    const { view, cells, grid } = this
    if (row < cells.length - 1) return this.enter(row + 1, column, 'end')
    if (view.state.readOnly) return
    const empty = row > 0 && cells[0].every((_, at) => !cellText(view.state, grid, row, at))
    if (!empty) return this.change((grid) => addRow(grid, row), row + 1, column)
    const { from, to } = grid.rows[row]
    const start = view.state.doc.lineAt(from).from
    // Text right below a table would be a row of it, so an empty line stays between them.
    view.dispatch({
      changes: { from: start, to, insert: '\n' },
      selection: { anchor: start + 1 },
      effects: setActive.of(null),
      scrollIntoView: true,
      userEvent: 'input.table',
    })
    view.focus()
  }
}

function draw(cell: HTMLElement, segments: Segment[]) {
  for (const { text, className, attributes } of segments) {
    if (!className) {
      cell.append(text)
      continue
    }
    const span = element(cell, 'span', className, text)
    for (const [name, value] of Object.entries(attributes ?? {})) span.setAttribute(name, value)
  }
}

export function tableWidget(state: EditorState, host: MarkdownHost, table: SyntaxNode) {
  const align = alignments(state, table)
  const nodes = [childOf(table, 'TableHeader')!, ...childrenOf(table, 'TableRow')]
  const rows = nodes.map((row) => {
    const cells = childrenOf(row, 'Cell')
    return align.map((_, column) =>
      cells[column] ? segmentsOf(state, host, cells[column]) : [],
    )
  })
  const active = state.field(activeCell)
  if (active?.table !== table.from) return new TableWidget(rows, align, host)
  const grid = readGrid(state, table)
  const text = cellText(state, grid, active.row, active.column)
  return new TableWidget(rows, align, host, active, text, hasRoom(state, grid.to))
}
