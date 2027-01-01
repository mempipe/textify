import { invertedEffects, isolateHistory } from '@codemirror/commands'
import {
  type ChangeSpec,
  type EditorState,
  Prec,
  StateField,
  Transaction,
} from '@codemirror/state'
import { EditorView, WidgetType } from '@codemirror/view'
import {
  backInBlock,
  blockAt,
  type Cell,
  drawnBlocks,
  found,
  inBlock,
  keep,
  leave,
  noteKeys,
  type Place,
  placeBack,
  userPlace,
} from './caret'
import { dispatchEdit, lines } from './change'
import { autolinkAddress } from './decode'
import {
  atEdge,
  button,
  closeMenu,
  element,
  hasRoom,
  isFocused,
  isMac,
  isMenuKey,
  isMenuOpen,
  type MenuItem,
  onLeave,
  openMenu,
  textField,
} from './fields'
import type { MarkdownHost } from './host'
import {
  canFollow,
  follow,
  linkLook,
  linkParts,
  type Look,
  nameClass,
  wikiLook,
  wikiParts,
} from './links'
import { holdStill } from './scroll'
import { childOf, childrenOf, endOf, type SyntaxNode } from './syntax'
import {
  addColumn,
  addRow,
  type Align,
  alignColumn,
  alignments,
  cellSpace,
  cellText,
  type Grid,
  isEmptyRow,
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
        case 'Hashtag':
        case 'Mention':
        case 'Extension':
          push(child.from, child.to, inside(nameClass(child)))
          break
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

const tableAt = (state: EditorState, pos: number) => {
  const block = blockAt(state, pos)
  return block?.kind === 'Table' ? block : undefined
}

/** The cell that is being edited. */
export const activeCell = StateField.define<Cell | null>({
  create: () => null,
  update(value, tr) {
    for (const effect of tr.effects) {
      // The application can change the text along with it, and leave no table there.
      if (effect.is(inBlock))
        return effect.value && tableAt(tr.state, effect.value.table) ? effect.value : null
    }
    const back = placeBack(tr)
    if (back) return cellBelow(tr.state, back)
    if (tr.state.field(userPlace) !== 'block') return null
    // Tables may not be drawn any more.
    if (tr.reconfigured && value && !tableAt(tr.state, value.table)) return null
    if (tr.selection) return cellAt(tr.state, tr.selection.main.head, value)
    return value && tr.docChanged && !tr.isUserEvent(TYPING) ? followCell(value, tr) : value
  },
})

function placeOf(state: EditorState): Place {
  if (state.field(userPlace) !== 'block') return []
  const cell = state.field(activeCell)
  const table = cell && tableAt(state, cell.table)
  if (!table) return [state.doc.lineAt(state.selection.main.head).from]
  const { rows } = readGrid(state, table)
  return [state.doc.lineAt(rows[cell.row].from).from, rows[0].slots[cell.column].from]
}

/** Keeps with a change in a block where the user was, and where it led, for its undo and redo. */
export const undoPlace = invertedEffects.of((tr) => {
  if (!tr.docChanged || tr.isUserEvent('undo') || tr.isUserEvent('redo')) return []
  const from = placeOf(tr.startState)
  return from.length
    ? [backInBlock.of({ to: keep(from, tr.changes), back: placeOf(tr.state) })]
    : []
})

/** Turns the two around for the next undo or redo. */
export const redoPlace = invertedEffects.of(({ effects, changes }) =>
  effects.flatMap((effect) => {
    if (!effect.is(backInBlock)) return []
    const { to, back } = effect.value
    return [backInBlock.of({ to: keep(back, changes), back: found(to, changes) })]
  }),
)

/**
 * The start of the line that an undo or a redo in a block goes to, until the caret is set. It is in
 * the state, because an application can change the text again before that.
 */
const lineBack = StateField.define<number | null>({
  create: () => null,
  update(line, tr) {
    const back = placeBack(tr)
    if (back) return back[0] ?? null
    return line === null || tr.selection ? null : tr.changes.mapPos(line, 1)
  },
})

/** Puts the note's caret where an undo or a redo in a block goes. */
export const caretBack = [
  lineBack,
  // The last one, so that the listeners of the application get the undo before this.
  Prec.lowest(
    EditorView.updateListener.of(({ view, transactions }) => {
      const { state } = view
      const line = state.field(lineBack)
      if (line === null || state.field(userPlace) !== 'block' || !transactions.some(placeBack)) return
      const cell = state.field(activeCell)
      const { from, to } = state.doc.lineAt(line)
      const { head } = state.selection.main
      const anchor = cell ? caretIn(state, cell)! : from <= head && head <= to ? head : from
      if (anchor === head) return
      view.dispatch({ selection: { anchor }, effects: inBlock.of(cell), scrollIntoView: true })
    }),
  ),
]

/** What is typed in a cell changes no other, and the cell stays where it is. */
const TYPING = 'input.type.table'

/** The cell at a place. The cells that a row doesn't have are all at its end. */
function cellAt(state: EditorState, pos: number, old: Cell | null): Cell | null {
  const table = tableAt(state, pos)
  if (!table) return null
  if (old?.table === table.from && caretIn(state, old) === pos) return old
  const { rows, columns } = readGrid(state, table)
  const row = Math.max(0, rows.findIndex(({ from, to }) => from <= pos && pos <= to))
  const column = rows[row].slots.findIndex(({ to }) => pos <= to)
  return { table: table.from, row, column: Math.min(column < 0 ? columns : column, columns - 1) }
}

/** The cell in the row on a line, and in the column whose header is at a place. */
function cellBelow(state: EditorState, [line, header]: Place) {
  const cell = line === undefined ? null : cellAt(state, line, null)
  if (!cell || header === undefined) return cell
  const column = columnAt(readGrid(state, tableAt(state, line)!), header)
  return column < 0 ? cell : { ...cell, column }
}

const columnAt = ({ rows }: Grid, header: number) =>
  rows[0].slots.findIndex(({ to }) => header <= to)

/** Where the note's caret is while a cell is edited: at its end. */
function caretIn(state: EditorState, { table, row, column }: Cell) {
  const line = readGrid(state, tableAt(state, table)!).rows[row]
  return line && (line.slots[column]?.to ?? line.to)
}

/**
 * Follows a cell through a change of someone else. Its row and its column can both move. The header
 * says where the column is, because a row can end before it.
 */
function followCell({ table, row, column }: Cell, { startState, state, changes }: Transaction) {
  const { rows } = readGrid(startState, tableAt(startState, table)!)
  const ranges = [rows[row], rows[0].slots[column]]
  // What takes a row or a column away also takes a line break or a pipe.
  let gone = false
  changes.iterChangedRanges((from, to) => {
    for (const range of ranges)
      gone ||= from <= range.from && range.to <= to && to - from > range.to - range.from
  })
  // A new row or column before this one goes before the place.
  const [line, slot] = ranges.map(({ from }) => changes.mapPos(from, 1))
  const next = gone ? undefined : tableAt(state, line)
  if (!next) return null
  const grid = readGrid(state, next)
  const cell = {
    table: next.from,
    row: grid.rows.findIndex(({ from, to }) => from <= line && line <= to),
    column: columnAt(grid, slot),
  }
  return cell.row < 0 || cell.column < 0 ? null : cell
}

const keyOf = (segments: Segment[], align: Align) => JSON.stringify([segments, align])

const tables = new WeakMap<Element, DrawnTable>()

/** What to select in a cell that is entered: all of it, or one place. */
type Select = 'all' | number
const END = Infinity

/** Puts the user in a cell. */
function goTo(view: EditorView, cell: Cell, select: Select) {
  view.dispatch({
    selection: { anchor: caretIn(view.state, cell)! },
    effects: inBlock.of(cell),
  })
  for (const node of view.contentDOM.children) tables.get(node)?.focus(select)
}

/** A cell in its table. Where the table starts isn't here, because it can move while it stays drawn. */
type Spot = Pick<Cell, 'row' | 'column'>

export class TableWidget extends WidgetType {
  private readonly look: string
  constructor(
    /** The cells of each row, from the header down. */
    readonly rows: readonly Segment[][][],
    readonly align: readonly Align[],
    readonly host: MarkdownHost,
    readonly active: Spot | null = null,
    /** The Markdown of the active cell, and the spaces around it. */
    readonly text = '',
    readonly space = { before: ' ', after: ' ' },
    /** Whether the line below is empty, where "Edit as text" shows. */
    readonly room = true,
  ) {
    super()
    this.look = JSON.stringify([rows, align, text, space, room])
  }
  eq(other: TableWidget) {
    const { active } = other
    return (
      this.look === other.look &&
      this.active?.row === active?.row &&
      this.active?.column === active?.column
    )
  }
  get estimatedHeight() {
    return this.rows.length * 38 + 10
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

type Part = 'row' | 'column'

class DrawnTable {
  readonly dom = document.createElement('div')
  private readonly box: HTMLElement
  private readonly scroller: HTMLElement
  private readonly table: HTMLTableElement
  /** The buttons that open the menus of a row and of a column. */
  private readonly handles: Record<Part, HTMLButtonElement>
  private readonly edits: HTMLButtonElement[]
  private cells: { dom: HTMLTableCellElement; key: string }[][] = []
  private align: readonly Align[] = []
  private host!: MarkdownHost
  private active: Spot | null = null
  /** The cell under the pointer, which has the handles while no cell is edited. */
  private over: Spot | null = null
  private field?: ReturnType<typeof textField> & { box: HTMLElement }
  private space = { before: ' ', after: ' ' }
  /** Whether the cell that is edited still has to be scrolled into sight. */
  private reveal = false

  constructor(readonly view: EditorView) {
    this.dom.className = 'md-table-wrap'
    this.box = element(this.dom, 'div', 'md-table-box')
    this.scroller = element(this.box, 'div', 'md-table-scroll')
    this.table = element(this.scroller, 'table', 'md-table')
    const handle = (part: Part, label: string) => {
      // A key that presses a button gives a click without a count.
      const node = button(this.box, '', label, ({ detail }) => this.menu(part, detail === 0))
      node.className = `md-handle md-handle-${part} md-icon md-icon-dots`
      node.setAttribute('aria-haspopup', 'menu')
      node.setAttribute('aria-expanded', 'false')
      return node
    }
    this.handles = { row: handle('row', 'Row'), column: handle('column', 'Column') }
    const add = (part: Part, label: string, press: () => void) => {
      const node = button(this.box, '', label, press)
      node.className = `md-add md-add-${part} md-icon md-icon-plus`
      return node
    }
    this.edits = [
      ...Object.values(this.handles),
      add('row', 'Add a row at the end', () => this.addRowAfter(this.cells.length - 1)),
      add('column', 'Add a column at the end', () => this.addColumnAfter(this.align.length - 1)),
    ]
    const text = button(this.box, 'Edit as text', '', () => this.openText())
    text.className = 'md-edit-text'
    this.dom.addEventListener('mousedown', (event) => this.mousedown(event))
    this.dom.addEventListener('keydown', (event) => this.keydown(event))
    this.dom.addEventListener('mouseover', ({ target }) => {
      const { row, column } = (target as Element).closest<HTMLElement>('[data-row]')?.dataset ?? {}
      if (row) this.point({ row: +row, column: +column! })
    })
    this.dom.addEventListener('mouseleave', () => this.point(null))
    this.scroller.addEventListener('scroll', () => this.place())
    if (typeof ResizeObserver === 'function')
      new ResizeObserver(() => this.place()).observe(this.table)
    onLeave(this.dom, () => {
      if (this.active) view.dispatch({ effects: inBlock.of(null) })
    })
    drawnBlocks.set(this.dom, {
      enter: (forward) => this.enter(forward ? 0 : this.cells.length - 1, 0, END),
      resume: () => {
        if (this.active && isFocused(this.dom)) {
          this.reveal = true
          this.place()
          return
        }
        const { state } = view
        const cell = state.field(activeCell) ?? cellAt(state, state.selection.main.head, null)
        goTo(view, cell!, END)
      },
    })
  }

  show({ rows, align, host, active, text, space, room }: TableWidget) {
    const focused = isFocused(this.dom)
    closeMenu(this.dom)
    this.host = host
    this.active = active
    this.align = align
    this.over = null
    this.dom.classList.toggle('md-room', room)
    for (const node of this.edits) node.hidden = this.view.state.readOnly
    const same =
      rows.length === this.cells.length && rows[0].length === this.cells[0].length
    if (!same) this.build(rows)
    rows.forEach((segments, row) =>
      segments.forEach((cell, column) => {
        const drawn = this.cells[row][column]
        const editing = active?.row === row && active.column === column
        drawn.dom.classList.toggle('md-active', editing)
        const key = keyOf(cell, align[column])
        // The table keeps its shape while someone types in the cell.
        if (drawn.key === key || (editing && drawn.key)) return
        drawn.key = key
        drawn.dom.dataset.align = align[column] ?? ''
        drawn.dom.replaceChildren()
        draw(drawn.dom, cell)
      }),
    )
    this.place()
    if (!active) {
      this.field?.box.remove()
      this.field = undefined
      return
    }
    const { row, column } = active
    const { area, box, show } = (this.field ??= this.edit())
    const name = this.cells[0][column].dom.textContent || `Column ${column + 1}`
    area.setAttribute('aria-label', row ? `${name}, row ${row}` : `Name of ${name}`)
    box.classList.toggle('md-cell-header', row === 0)
    box.dataset.align = align[column] ?? ''
    // Not while someone types a space at the end.
    if (show(text)) this.space = space
    if (focused && !isFocused(this.dom)) area.focus({ preventScroll: true })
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

  /** Makes the text area, which `place` puts over the cell. */
  private edit() {
    const { view } = this
    const box = element(this.box, 'div', 'md-cell-editor')
    const field = textField(box, false, (text) => {
      const { active } = this
      if (!active) return false
      const changes = setCell(view.state, this.grid, active.row, active.column, text, this.space)
      return dispatchEdit(view, { changes, userEvent: TYPING })
    })
    field.area.readOnly = view.state.readOnly
    if (!view.state.readOnly) field.area.setAttribute('aria-keyshortcuts', 'Shift+F10')
    return { ...field, box }
  }

  /** Starts in the cell that is edited, if it is in this table. */
  focus(select: Select) {
    const { active, field } = this
    if (!active || !field) return
    const { area } = field
    // A screen reader says which cell this is only when the focus comes to it.
    area.blur()
    area.focus({ preventScroll: true })
    const place = Math.min(select === 'all' ? 0 : select, area.value.length)
    area.setSelectionRange(place, select === 'all' ? area.value.length : place)
    this.reveal = true
    this.place()
  }

  private get here() {
    return this.active ?? this.over
  }

  private point(over: DrawnTable['over']) {
    if (this.active || isMenuOpen(this.dom)) return
    if (over?.row === this.over?.row && over?.column === this.over?.column) return
    this.over = over
    this.place()
  }

  /** Puts the handles at the row and the column that is in use, and the text area over its cell. */
  private place() {
    this.box.classList.toggle('md-has-handles', this.here !== null)
    if (!this.here) return
    this.view.requestMeasure({
      key: this,
      read: () => {
        const { here } = this
        const cell = here && this.cells[here.row]?.[here.column]?.dom
        if (!cell || !cell.isConnected) return null
        return {
          cell,
          at: cell.getBoundingClientRect(),
          box: this.box.getBoundingClientRect(),
          note: this.dom.getBoundingClientRect(),
        }
      },
      write: (measured) => {
        if (!measured) return
        const { cell, at, box, note } = measured
        const { row, column } = this.handles
        row.style.top = `${at.top - box.top + at.height / 2}px`
        // The handle of a column that is partly out of sight stays over the part that isn't.
        const middle = (Math.max(at.left, box.left) + Math.min(at.right, box.right)) / 2 - box.left
        column.style.left = `${Math.max(18, Math.min(middle, box.width - 18))}px`
        if (!this.field) return
        const { style } = this.field.box
        const left = Math.max(at.left, box.left)
        const right = Math.min(at.right, box.right)
        // It grows to the side that has more room.
        const forward = note.right - left >= right - note.left
        style.left = forward ? `${left - box.left}px` : ''
        style.right = forward ? '' : `${box.right - right}px`
        style.top = `${at.top - box.top}px`
        style.minWidth = `${right - left}px`
        style.minHeight = `${at.height}px`
        const room = forward ? note.right - left : right - note.left
        style.maxWidth = `${Math.min(Math.max(at.width, 300), room)}px`
        if (this.reveal) cell.scrollIntoView?.({ block: 'nearest', inline: 'nearest' })
        this.reveal = false
      },
    })
  }

  private get node() {
    // An edit above a widget that is kept can have moved it, so ask where it is now.
    return tableAt(this.view.state, this.view.posAtDOM(this.dom))!
  }

  private get grid() {
    return readGrid(this.view.state, this.node)
  }

  private enter(row: number, column: number, select: Select) {
    goTo(this.view, { table: this.view.posAtDOM(this.dom), row, column }, select)
  }

  /** Changes rows or columns, and goes on in the given cell. */
  private change(edit: (grid: Grid) => ChangeSpec, row: number, column: number) {
    const { view, node } = this
    if (view.state.readOnly) return
    const table = node.from
    // Undo comes back to here.
    if (!this.active) goTo(view, { table, row: 0, column: 0, ...this.over }, END)
    const { state } = view
    const changes = state.changes(edit(readGrid(state, node)))
    const tr = state.update({
      changes,
      effects: inBlock.of({ table, row, column }),
      annotations: [Transaction.userEvent.of('input.table'), isolateHistory.of('full')],
    })
    // An application can refuse a part of it, and a table with only the rest would be wrong. It can also
    // change the text above.
    const [to, end] = [changes, tr.changes].map((set) => set.mapPos(endOf(node), 1))
    const from = end - (to - table)
    const whole = changes.apply(state.doc).sliceString(table, to) === tr.newDoc.sliceString(from, end)
    if (whole) view.dispatch(tr)
    // The menu had the focus, so something else gets it in any case.
    const cell = view.state.field(activeCell)
    if (cell) goTo(view, cell, END)
    else view.focus()
  }

  private addRowAfter(row: number, column = this.here?.column ?? 0) {
    this.change((grid) => addRow(grid, row), row + 1, column)
  }

  private addColumnAfter(column: number) {
    this.change((grid) => addColumn(this.view.state, grid, column), 0, column + 1)
  }

  /** Moves a row up or down, if there is a row to change places with. The header stays. */
  private moveRow(row: number, column: number, step: 1 | -1) {
    const to = row + step
    if (row < 1 || to < 1 || to >= this.cells.length) return
    this.change((grid) => swapRows(this.view.state, grid, Math.min(row, to)), to, column)
  }

  private openText() {
    const { view, here } = this
    const slot = here && this.grid.rows[here.row].slots[here.column]
    const anchor = slot?.from ?? this.node.from
    view.dispatch({ selection: { anchor }, scrollIntoView: true, userEvent: 'select' })
    view.focus()
  }

  private menu(part: Part, byKey: boolean) {
    const { here, view, cells, align } = this
    if (!here || view.state.readOnly) return
    const { row, column } = here
    const last = { row: cells.length - 1, column: align.length - 1 }
    const keys = (arrow: string) => (isMac ? `⌥${arrow}` : `Alt+${arrow}`)
    const swap = (first: number, to: number) =>
      this.change((grid) => swapColumns(view.state, grid, first), row, to)
    const items: Record<Part, MenuItem[][]> = {
      row: [
        [
          { text: 'Insert above', disabled: row === 0, run: () => this.addRowAfter(row - 1) },
          { text: 'Insert below', run: () => this.addRowAfter(row) },
        ],
        [
          {
            text: 'Move up',
            keys: keys('↑'),
            disabled: row < 2,
            run: () => this.moveRow(row, column, -1),
          },
          {
            text: 'Move down',
            keys: keys('↓'),
            disabled: row === 0 || row === last.row,
            run: () => this.moveRow(row, column, 1),
          },
        ],
        [
          {
            text: 'Delete row',
            danger: true,
            disabled: row === 0,
            run: () =>
              this.change(
                (grid) => removeRow(view.state, grid, row),
                Math.min(row, last.row - 1),
                column,
              ),
          },
        ],
      ],
      column: [
        (['left', 'center', 'right'] as const).map((side) => ({
          text: `Align ${side}`,
          icon: `md-icon-${side}`,
          checked: align[column] === side,
          run: () => {
            const next = align[column] === side ? null : side
            this.change((grid) => alignColumn(view.state, grid, column, next), row, column)
          },
        })),
        [
          { text: 'Insert left', run: () => this.addColumnAfter(column - 1) },
          { text: 'Insert right', run: () => this.addColumnAfter(column) },
        ],
        [
          {
            text: 'Move left',
            disabled: column === 0,
            run: () => swap(column - 1, column - 1),
          },
          {
            text: 'Move right',
            disabled: column === last.column,
            run: () => swap(column, column + 1),
          },
        ],
        [
          {
            text: 'Delete column',
            danger: true,
            disabled: last.column === 0,
            run: () =>
              this.change(
                (grid) => removeColumn(view.state, grid, column),
                row,
                Math.min(column, last.column - 1),
              ),
          },
        ],
      ],
    }
    const mark = (danger: boolean | null) => {
      const marked = part === 'row' ? cells[row] : cells.map((line) => line[column])
      for (const { dom } of marked) {
        dom.classList.toggle('md-marked', danger === false)
        dom.classList.toggle('md-marked-danger', danger === true)
      }
    }
    openMenu(
      view,
      this.dom,
      this.handles[part],
      items[part].map((group) => ({ items: group })),
      {
        above: part === 'column',
        byKey,
        point: (item) => mark(item && (item.danger ?? false)),
        turn: () => this.menu(part === 'row' ? 'column' : 'row', true),
      },
    )
    if (isMenuOpen(this.dom)) mark(false)
  }

  private mousedown(event: MouseEvent) {
    const target = event.target as HTMLElement
    if (event.button !== 0 || target.closest('button, textarea, .md-menu')) return
    const open = isMac ? event.metaKey : event.ctrlKey
    if (open && follow(this.view, this.host, target)) {
      event.preventDefault()
      return
    }
    // A press on the table's own scrollbar scrolls it.
    const scrollbar = this.scroller.offsetHeight - this.scroller.clientHeight
    const bottom = this.scroller.getBoundingClientRect().bottom - scrollbar
    if (target === this.scroller && scrollbar > 2 && event.clientY >= bottom) return
    event.preventDefault()
    const cell = target.closest<HTMLElement>('[data-row]')
    if (!cell) return
    const [row, column] = [+cell.dataset.row!, +cell.dataset.column!]
    // Other cells show less than their Markdown, so a place in one isn't the same in the other.
    const plain = cell.textContent === cellText(this.view.state, this.grid, row, column)
    const { top } = cell.getBoundingClientRect()
    this.enter(row, column, plain ? textOffset(cell, event) : END)
    holdStill(this.view, top, () => (cell.isConnected ? cell.getBoundingClientRect().top : undefined))
  }

  private keydown(event: KeyboardEvent) {
    const { view, active } = this
    if (!active || event.isComposing) return
    if (noteKeys(view, event)) return
    const { row, column } = active
    const rows = this.cells.length
    const columns = this.cells[0].length
    const at = row * columns + column
    const last = rows * columns - 1
    const { key } = event
    const out = (forward: boolean) => leave(view, this.dom, forward)
    /** Goes to a cell in reading order, or out of the table. */
    const go = (index: number, select: Select) => {
      if (index < 0 || index > last) return out(index > 0)
      this.enter(Math.floor(index / columns), index % columns, select)
      return true
    }
    let done = false
    if (key === 'Escape') {
      done = true
      if (!out(true)) this.openText()
    } else if (event.target !== this.field?.area) return
    else if (isMenuKey(event)) {
      done = true
      this.menu('row', true)
    } else if (event.altKey && !event.metaKey && !event.ctrlKey && /^Arrow(?:Up|Down)$/.test(key)) {
      done = true
      this.moveRow(row, column, key === 'ArrowUp' ? -1 : 1)
    } else if (event.altKey || event.metaKey || event.ctrlKey) return
    else if (key === 'Tab') {
      done = true
      if (at === last && !event.shiftKey && !view.state.readOnly) this.addRowAfter(row, 0)
      else done = go(at + (event.shiftKey ? -1 : 1), 'all')
    } else if (key === 'Enter') {
      done = true
      this.nextRow(row, column)
    } else if (/^Arrow/.test(key) && !event.shiftKey && atEdge(event.target as Element, key))
      done =
        key === 'ArrowUp'
          ? row > 0
            ? go(at - columns, END)
            : out(false)
          : key === 'ArrowDown'
            ? row < rows - 1
              ? go(at + columns, END)
              : out(true)
            : key === 'ArrowLeft'
              ? go(at - 1, END)
              : go(at + 1, 0)
    if (done) event.preventDefault()
  }

  /** Goes to the row below. Below the last there is a new one, and an empty last row is removed. */
  private nextRow(row: number, column: number) {
    const { view, cells, grid } = this
    if (row < cells.length - 1) return this.enter(row + 1, column, END)
    if (view.state.readOnly) return
    if (!row || !isEmptyRow(view.state, grid, row)) return this.addRowAfter(row, column)
    const { from, to } = grid.rows[row]
    const start = view.state.doc.lineAt(from).from
    // Text right below a table would be a row of it, so an empty line stays between them.
    const tr = view.state.update({
      changes: { from: start, to, insert: lines('\n') },
      selection: { anchor: start + 1 },
      scrollIntoView: true,
      annotations: [Transaction.userEvent.of('input.table'), isolateHistory.of('full')],
    })
    if (!tr.docChanged) return
    view.dispatch(tr)
    view.focus()
  }
}

/** How many letters of a node's text are before the pointer, or all if the browser can't say. */
function textOffset(node: HTMLElement, { clientX, clientY }: MouseEvent) {
  const page = node.ownerDocument
  const at = page.caretPositionFromPoint?.(clientX, clientY)
  const old = at ? null : page.caretRangeFromPoint?.(clientX, clientY)
  const inside = at?.offsetNode ?? old?.startContainer
  if (!inside || !node.contains(inside)) return END
  const before = page.createRange()
  before.setStart(node, 0)
  before.setEnd(inside, at?.offset ?? old!.startOffset)
  return before.toString().length
}

function draw(cell: HTMLElement, segments: Segment[]) {
  for (const { text, className, attributes } of segments) {
    if (!className) {
      cell.append(text)
      continue
    }
    const span = element(cell, 'span', className, text)
    for (const [name, value] of Object.entries(attributes ?? {})) span.setAttribute(name, value)
    // A click edits the cell, so a link needs a key.
    if (canFollow(span)) span.title = `${isMac ? '⌘' : 'Ctrl'}-click to open`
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
  const room = hasRoom(state, endOf(table))
  const active = state.field(activeCell)
  if (active?.table !== table.from) return new TableWidget(rows, align, host, null, '', undefined, room)
  const grid = readGrid(state, table)
  const text = cellText(state, grid, active.row, active.column)
  const space = cellSpace(state, grid, active.row, active.column)
  return new TableWidget(rows, align, host, active, text, space, room)
}
