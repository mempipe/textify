import { afterEach, expect, onTestFinished, test } from 'vitest'
import {
  deleteCharBackward,
  deleteCharForward,
  redo,
  undo,
} from '@codemirror/commands'
import {
  type ChangeSpec,
  EditorSelection,
  EditorState,
  type SelectionRange,
  StateEffect,
  Transaction,
} from '@codemirror/state'
import { EditorView, runScopeHandlers } from '@codemirror/view'
import { markdownEditor } from '../src/index'
import { noteOf } from '../src/syntax'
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
} from '../src/table-edit'
import { tableWidget } from '../src/table'
import { createEditor, module } from './setup'

const views: EditorView[] = []
afterEach(() => {
  for (const view of views.splice(0)) view.destroy()
  document.body.replaceChildren()
})

const TABLE = '| Task | Days |\n| :--- | ---: |\n| **Design** | 3 |\n| Review | 12 |'

function setup(table = TABLE, before = 'Before\n\n', after = '\n\nAfter') {
  const parent = document.body.appendChild(document.createElement('div'))
  const { view } = createEditor(parent, before + table + after)
  views.push(view)
  const cell = (row: number, column: number) =>
    view.dom.querySelector<HTMLElement>(`[data-row='${row}'][data-column='${column}']`)!
  return {
    view,
    cell,
    area: () => document.activeElement as HTMLTextAreaElement,
    /** Where the focus is, as row and column. */
    at() {
      if (!document.activeElement!.closest('.md-cell-editor')) return null
      const { row, column } = view.dom.querySelector<HTMLElement>('.md-active')!.dataset
      return [+row!, +column!]
    },
    click(row: number, column: number, init: MouseEventInit = {}) {
      cell(row, column).dispatchEvent(
        new MouseEvent('mousedown', { bubbles: true, cancelable: true, ...init }),
      )
    },
    hover: (row: number, column: number) =>
      cell(row, column).dispatchEvent(new MouseEvent('mouseover', { bubbles: true })),
    key(key: string, init: KeyboardEventInit = {}) {
      const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...init })
      document.activeElement!.dispatchEvent(event)
      return event
    },
    type(text: string) {
      const area = document.activeElement as HTMLTextAreaElement
      area.value = text
      area.dispatchEvent(new Event('input', { bubbles: true }))
    },
    /** Presses an item of the menu of the row or the column. */
    choose(part: 'Row' | 'Column', label: string) {
      view.dom.querySelector<HTMLButtonElement>(`.md-table-box > [aria-label='${part}']`)!.click()
      const items = Array.from(view.dom.querySelectorAll<HTMLButtonElement>('.md-menu button'))
      const item = items.find((node) => (node.title || node.firstChild!.textContent) === label)!
      expect(item.disabled, label).toBe(false)
      item.click()
    },
    /** The items of both menus that can't be used. */
    disabled: () =>
      ['Row', 'Column'].flatMap((part) => {
        const handle = view.dom.querySelector<HTMLButtonElement>(`.md-table-box > [aria-label='${part}']`)!
        handle.click()
        const items = Array.from(view.dom.querySelectorAll('.md-menu :disabled'))
        handle.click()
        return items.map((node) => node.firstChild!.textContent)
      }),
    text: () => view.state.doc.toString().slice(before.length, -after.length || undefined),
  }
}

test('typing in a cell writes only that cell', () => {
  const { click, type, text, area, cell } = setup()
  click(1, 0)
  expect(area().value).toBe('**Design**')
  type('a|b')
  expect(text()).toBe(TABLE.replace('**Design**', 'a\\|b'))
  expect(area().value).toBe('a|b')
  for (const part of ['c', 'c ', 'c d']) type(part)
  type('c\nd')
  expect(text()).toBe(TABLE.replace('**Design**', 'c d'))
  type('')
  type('*x*')
  click(2, 1)
  expect(cell(1, 0).querySelector('.md-em')?.textContent).toBe('x')
  expect(area().getAttribute('aria-label')).toBe('Days, row 2')
  type('')
  expect(text()).toBe('| Task | Days |\n| :--- | ---: |\n| *x* | 3 |\n| Review |  |')
})

test('keys go from cell to cell, and out of the table', () => {
  const { view, click, key, at, area } = setup()
  click(0, 0)
  key('Tab')
  expect(at()).toEqual([0, 1])
  key('Tab')
  expect(at()).toEqual([1, 0])
  expect(area().value.slice(area().selectionStart, area().selectionEnd)).toBe('**Design**')
  // An arrow first drops the selection, as in any field.
  expect(key('ArrowRight').defaultPrevented).toBe(false)
  area().setSelectionRange(10, 10)
  key('ArrowRight')
  expect(at()).toEqual([1, 1])
  expect(area().selectionStart).toBe(0)
  key('ArrowLeft')
  expect([at(), area().selectionStart]).toEqual([[1, 0], 10])
  key('Enter')
  expect(at()).toEqual([2, 0])
  key('ArrowUp')
  key('Tab', { shiftKey: true })
  expect(at()).toEqual([0, 1])
  key('ArrowUp')
  expect(at()).toBeNull()
  expect(view.state.selection.main.head).toBe('Before\n'.length)
  click(1, 0)
  key('Escape')
  expect(view.state.selection.main.head).toBe(`Before\n\n${TABLE}\n`.length)
  expect(view.dom.querySelector('textarea')).toBeNull()
})

test('a key opens the menu of the row, and goes on to that of the column', () => {
  const { click, key, at, text, view } = setup()
  const item = () => {
    const node = document.activeElement as HTMLElement
    return node.title || node.firstChild!.textContent
  }
  click(1, 0)
  key('F10', { shiftKey: true })
  expect(item()).toBe('Insert above')
  expect(view.dom.querySelectorAll('.md-marked')).toHaveLength(2)
  key('ArrowDown')
  key('ArrowDown')
  // The first row can't move up, so that item is passed over.
  expect(item()).toBe('Move down')
  key('ArrowDown')
  expect(view.dom.querySelectorAll('.md-marked-danger')).toHaveLength(2)
  key('ArrowRight')
  expect(item()).toBe('Align left')
  expect(view.dom.querySelectorAll('.md-marked-danger')).toHaveLength(0)
  key('ArrowRight')
  expect(item()).toBe('Align center')
  key('Escape')
  expect(view.dom.querySelector('.md-menu, .md-marked')).toBeNull()
  expect(at()).toEqual([1, 0])
  key('ArrowDown', { altKey: true })
  key('ArrowDown', { altKey: true })
  expect(at()).toEqual([2, 0])
  key('ArrowUp', { altKey: true })
  key('ArrowUp', { altKey: true })
  expect([at(), text()]).toEqual([[1, 0], TABLE])
})

test('the menu works for the cell under the pointer, before one is edited', async () => {
  const { hover, choose, at, text, view, cell } = setup()
  hover(2, 1)
  view.dom.querySelector<HTMLButtonElement>(".md-table-box > [aria-label='Row']")!.click()
  ;(document.activeElement as HTMLElement).blur()
  await Promise.resolve()
  expect(view.dom.querySelector('.md-menu')).toBeNull()
  hover(2, 1)
  choose('Row', 'Delete row')
  expect(at()).toEqual([1, 1])
  expect(text()).toBe('| Task | Days |\n| :--- | ---: |\n| **Design** | 3 |')
  view.dom.querySelector<HTMLButtonElement>('.md-add-row')!.click()
  expect(at()).toEqual([2, 1])
  view.dom.querySelector<HTMLButtonElement>('.md-add-column')!.click()
  expect(at()).toEqual([0, 2])
  expect(cell(2, 2)).not.toBeNull()
})

test('Tab in the last cell adds a row', () => {
  const { click, key, at, text } = setup()
  click(2, 1)
  key('Tab')
  expect(at()).toEqual([3, 0])
  expect(text()).toBe(`${TABLE}\n|  |  |`)
})

test('the focus can go from the cell to the menu without leaving the table', async () => {
  const { view, click, area } = setup()
  click(2, 1)
  // In a browser nothing has the focus yet when the cell has lost it.
  Object.defineProperty(document, 'activeElement', { value: document.body, configurable: true })
  const relatedTarget = view.dom.querySelector('.md-handle')
  view.dom
    .querySelector('textarea')!
    .dispatchEvent(new FocusEvent('focusout', { bubbles: true, relatedTarget }))
  await Promise.resolve()
  delete (document as { activeElement?: Element }).activeElement
  expect(area().value).toBe('12')
})

test('an arrow key goes from the note into the nearest row', () => {
  const { view, at } = setup()
  const arrow = (from: number, key: string) => {
    view.dispatch({ selection: { anchor: from } })
    // jsdom has no layout, so say where the caret would go.
    view.moveVertically = ((range: { head: number }, forward: boolean) => ({
      head: range.head + (forward ? 1 : -1),
    })) as unknown as typeof view.moveVertically
    runScopeHandlers(view, new KeyboardEvent('keydown', { key }), 'editor')
    return at()
  }
  expect(arrow('Before\n'.length, 'ArrowDown')).toEqual([0, 0])
  expect(arrow(`Before\n\n${TABLE}\n`.length, 'ArrowUp')).toEqual([2, 0])
})

test('Enter in the last row adds one, and in an empty last row goes on below the table', () => {
  const { view, click, key, at, text, type } = setup()
  click(2, 1)
  key('Enter')
  expect(at()).toEqual([3, 1])
  type('1')
  key('Enter')
  expect(text()).toBe(`${TABLE}\n|  | 1 |\n|  |  |`)
  key('Enter')
  expect(text()).toBe(`${TABLE}\n|  | 1 |\n\n`)
  expect(view.state.doc.lineAt(view.state.selection.main.head).number).toBe(9)
  view.dispatch(view.state.replaceSelection('Text'))
  const kinds = noteOf(view.state).blocks.map(({ kind }) => kind)
  expect(kinds.filter((kind) => kind !== 'Trivia')).toEqual([
    'Paragraph',
    'Table',
    'Paragraph',
    'Paragraph',
  ])
})

test('the menus change rows and columns, and stay with the cell', () => {
  const { click, choose, text, at, disabled } = setup()
  click(1, 0)
  expect(disabled()).toEqual(['Move up', 'Move left'])
  choose('Row', 'Move down')
  expect(at()).toEqual([2, 0])
  choose('Column', 'Move right')
  expect(at()).toEqual([2, 1])
  expect(text()).toBe('| Days | Task |\n| ---: | :--- |\n| 12 | Review |\n| 3 | **Design** |')
  choose('Column', 'Align center')
  choose('Column', 'Insert right')
  expect(at()).toEqual([0, 2])
  click(2, 2)
  choose('Row', 'Insert below')
  expect(at()).toEqual([3, 2])
  expect(text()).toBe(
    '| Days | Task |  |\n| ---: | :---: | --- |\n| 12 | Review |  |\n| 3 | **Design** |  |\n|  |  |  |',
  )
  choose('Row', 'Delete row')
  choose('Column', 'Delete column')
  choose('Column', 'Align center')
  expect(at()).toEqual([2, 1])
  expect(text()).toBe('| Days | Task |\n| ---: | --- |\n| 12 | Review |\n| 3 | **Design** |')
  choose('Row', 'Insert above')
  choose('Column', 'Insert left')
  expect(at()).toEqual([0, 1])
  expect(text()).toBe(
    '| Days |  | Task |\n| ---: | --- | --- |\n| 12 |  | Review |\n|  |  |  |\n| 3 |  | **Design** |',
  )
  choose('Column', 'Delete column')
  choose('Column', 'Delete column')
  expect(disabled()).toEqual([
    ...['Insert above', 'Move up', 'Move down', 'Delete row'],
    ...['Move left', 'Move right', 'Delete column'],
  ])
})

test('undo in a cell is the undo of the note', () => {
  const { view, click, type, choose, key, text } = setup()
  click(1, 1)
  type('4')
  choose('Row', 'Insert below')
  key('z', { ctrlKey: true })
  key('z', { ctrlKey: true })
  expect(text()).toBe(TABLE)
  expect(view.dom.querySelector('table')).not.toBeNull()
})

test("another person's change moves the cell that is in use, and one that takes it away ends it", () => {
  const { view, click, type, at, area } = setup()
  click(2, 0)
  area().setSelectionRange(2, 2)
  const line = view.state.doc.line(5).from
  view.dispatch({ changes: { from: line, insert: '| new | 1 |\n' } })
  expect(at()).toEqual([3, 0])
  view.dispatch({ changes: { from: 0, insert: 'More ' } })
  type('Review!')
  expect(view.state.doc.line(7).text).toBe('| Review! | 12 |')
  const last = view.state.doc.line(7)
  view.dispatch({ changes: { from: last.from - 1, to: last.to } })
  expect(view.dom.querySelector('textarea')).toBeNull()
  expect(view.state.doc.toString()).not.toContain('Review')
})

test('the caret of a cell stays where it is while someone types', () => {
  const { view, click, key, area, choose } = setup()
  const caret = () => [area().value, area().selectionStart, area().selectionEnd]
  /** Types as a browser does, at the caret. */
  const letters = (text: string) => {
    for (const letter of text) {
      area().setRangeText(letter, area().selectionStart, area().selectionEnd, 'end')
      area().dispatchEvent(new Event('input', { bubbles: true }))
    }
  }
  click(1, 0)
  key('Tab')
  expect(caret()).toEqual(['3', 0, 1])
  letters('456')
  expect(caret()).toEqual(['456', 3, 3])
  area().setSelectionRange(1, 1)
  letters('xy')
  expect(caret()).toEqual(['4xy56', 3, 3])
  // Another person types elsewhere, in the cell, and in the table's shape.
  view.dispatch({ changes: { from: 0, insert: 'More ' } })
  const at = view.state.doc.toString().indexOf('4xy')
  view.dispatch({ changes: { from: at, insert: '__' } })
  expect(caret()).toEqual(['__4xy56', 5, 5])
  view.dispatch({ changes: { from: view.state.doc.line(6).to, insert: '\n| new | 1 |' } })
  expect(caret()).toEqual(['__4xy56', 5, 5])
  choose('Row', 'Insert above')
  expect(caret()).toEqual(['', 0, 0])
})

test("another person's change elsewhere leaves an open menu", () => {
  const { view, click, key } = setup()
  click(1, 0)
  key('F10', { shiftKey: true })
  view.dispatch({ changes: { from: 0, insert: 'More ' } })
  expect(view.dom.querySelector('.md-menu')).not.toBeNull()
})

test('a click puts the caret at its letter when the cell shows its Markdown', () => {
  const { view, cell, click, area } = setup()
  const page = document as unknown as { caretPositionFromPoint?: unknown }
  onTestFinished(() => void delete page.caretPositionFromPoint)
  page.caretPositionFromPoint = () => ({ offsetNode: cell(2, 0).firstChild, offset: 2 })
  click(2, 0)
  expect([area().value, area().selectionStart]).toEqual(['Review', 2])
  click(1, 0)
  expect([area().value, area().selectionStart]).toEqual(['**Design**', 10])
  expect(view.state.doc.toString()).toContain(TABLE)
})

test("another person's change of the columns or rows leaves the cell that is in use", () => {
  const PLAIN = 'a|b|c\n-|-|-\nd|e|f\ng|h|i'
  const FRAMED = PLAIN.replaceAll('|', ' | ').replace(/^.*$/gm, '| $& |')
  for (const table of [PLAIN, FRAMED])
    for (const [row, column, edit] of [
      [1, 1, (state, grid) => addColumn(state, grid, 0)],
      [1, 1, (state, grid) => addColumn(state, grid, 1)],
      [1, 0, (state, grid) => addColumn(state, grid, -1)],
      [1, 2, (state, grid) => removeColumn(state, grid, 1)],
      [1, 1, (state, grid) => removeColumn(state, grid, 0)],
      [1, 1, (state, grid) => swapColumns(state, grid, 1)],
      [1, 0, (state, grid) => swapRows(state, grid, 1)],
      [2, 0, (_, grid) => addRow(grid, 1)],
      [2, 0, (state, grid) => removeRow(state, grid, 1)],
    ] as [number, number, (state: EditorState, grid: Grid) => ChangeSpec][]) {
      const { view, click, type, area } = setup(table)
      click(row, column)
      const { value } = area()
      const node = noteOf(view.state).blocks.find(({ kind }) => kind === 'Table')!
      view.dispatch({ changes: edit(view.state, readGrid(view.state, node)) })
      expect(area().value, `${edit}\n${table}`).toBe(value)
      type(`${value}!`)
      expect(view.state.doc.toString()).toContain(`${value}!`)
      expect(view.state.doc.toString().replace(/[^a-i]/g, '').length).toBeGreaterThan(5)
      view.destroy()
    }
})

test('undo goes back to the cell or the text of its change', () => {
  const { view, click, type, choose, key, at, hover } = setup()
  view.dispatch({ changes: { from: 0, insert: '!' }, selection: { anchor: 1 } })
  click(1, 1)
  type('4')
  click(2, 0)
  choose('Row', 'Insert below')
  expect(at()).toEqual([3, 0])
  key('z', { ctrlKey: true })
  expect(at()).toEqual([2, 0])
  key('z', { ctrlKey: true })
  expect(at()).toEqual([1, 1])
  key('z', { ctrlKey: true })
  expect(at()).toBeNull()
  expect(document.activeElement).toBe(view.contentDOM)
  expect(view.state.selection.main.head).toBe(0)
  // Also when the button is used from outside the table.
  hover(2, 1)
  view.dom.querySelector<HTMLElement>('.md-add-row')!.click()
  key('z', { ctrlKey: true })
  expect(at()).toEqual([2, 1])
})

test('the undo that comes with shared text goes back to its cell', () => {
  const { view, click, type, at } = setup()
  click(1, 1)
  const { head } = view.state.selection.main
  type('4')
  click(2, 0)
  // It sets the selection that it kept, in a transaction without an event.
  view.dispatch({ selection: { anchor: head } })
  expect(at()).toEqual([1, 1])
})

test('undo stays in a cell that its row does not have', () => {
  for (const table of ['a|b|c\n-|-|-\nx', '|a|b|c|\n|-|-|-|\n|x|']) {
    const own = setup(table)
    own.click(1, 2)
    own.type('hello')
    own.key('z', { ctrlKey: true })
    expect(own.text()).toBe(table)
    expect(own.at()).toEqual([1, 2])
    // The one of shared text first takes the text away, and then sets the selection that it kept.
    const { view, click, type, at, text } = setup(table)
    click(1, 2)
    const { head } = view.state.selection.main
    const before = view.state.doc.length
    type('hello')
    view.dispatch({ changes: { from: head, to: head + view.state.doc.length - before } })
    view.dispatch({ selection: { anchor: head } })
    expect(text()).toBe(table)
    expect(at()).toEqual([1, 2])
  }
})

test('undo from the text goes back to the cell, and keeps the table', async () => {
  const { view, click, type, at, area } = setup()
  click(1, 1)
  type('4')
  view.focus()
  await Promise.resolve()
  view.dispatch({ selection: { anchor: view.state.doc.length }, userEvent: 'select' })
  undo(view)
  await Promise.resolve()
  expect(at()).toEqual([1, 1])
  expect(area().value).toBe('3')
})

test('Delete above a table and Backspace below it go into it, and remove nothing', async () => {
  const { view, at } = setup(TABLE, 'Before\n', '\n\nAfter')
  const doc = view.state.doc.toString()
  const press = async (anchor: number, key: string) => {
    view.focus()
    view.dispatch({ selection: { anchor }, userEvent: 'select' })
    runScopeHandlers(view, new KeyboardEvent('keydown', { key }), 'editor')
    await Promise.resolve()
    expect(view.state.doc.toString()).toBe(doc)
    return at()
  }
  expect(await press('Before'.length, 'Delete')).toEqual([0, 0])
  expect(await press(`Before\n${TABLE}\n`.length, 'Backspace')).toEqual([2, 1])
})

test('undo and redo go to the cell of the change where a row has neither cell', async () => {
  const { view, click, type, at, area } = setup('| A | B | C |\n| - | - | - |\n| x |')
  for (const [changed, other] of [[2, 1], [1, 2]]) {
    click(1, changed)
    type('q')
    click(1, other)
    undo(view)
    expect([at(), area().value]).toEqual([[1, changed], ''])
    click(1, other)
    redo(view)
    expect([at(), area().value]).toEqual([[1, changed], 'q'])
    undo(view)
  }
})

test('undo goes to the cell of its change after others moved it', () => {
  const table = '| A | B | C |\n| - | - | - |\n| x |'
  const moves: [ChangeSpec, number[]][] = [
    [{ from: 0, insert: 'More\n\n' }, [1, 1]],
    [{ from: 8 + table.indexOf('| x'), insert: '| y |\n' }, [2, 1]],
    // A new column, which only the lines above have.
    [[{ from: 9, insert: ' Z |' }, { from: 23, insert: ' - |' }], [1, 2]],
  ]
  for (const [changes, at] of moves) {
    const { view, click, type, at: here } = setup(table)
    click(1, 1)
    type('q')
    view.dispatch({ changes, annotations: Transaction.addToHistory.of(false) })
    expect(here()).toEqual(at)
    undo(view)
    expect([here(), view.state.doc.toString().includes('q')]).toEqual([at, false])
    view.destroy()
  }
})

test('the empty line below a table stays, or the next text would be a row', async () => {
  const deleteLine = (view: EditorView) => {
    const { head } = view.state.selection.main
    view.dispatch({ changes: { from: head - 1, to: head }, userEvent: 'delete.line' })
  }
  for (const [run, after, caret] of [
    [deleteCharForward, '\n\nAfter', 1],
    [deleteCharBackward, '\n\nAfter', 1],
    [deleteLine, '\n\nAfter', 1],
    [deleteCharForward, '\n  \nAfter', 3],
    [deleteCharBackward, '\n  \nAfter', 4],
  ] as const) {
    const { view, at } = setup(TABLE, '', after)
    view.focus()
    view.dispatch({ selection: { anchor: TABLE.length + caret }, userEvent: 'select' })
    run(view)
    await Promise.resolve()
    expect([view.state.doc.toString(), at()]).toEqual([TABLE + after, [2, 1]])
  }
})

test('a selection below a table goes, and an empty line stays', () => {
  const { view } = setup(TABLE, '', '\n\nText\n\nAfter')
  const anchor = TABLE.length + 1
  view.dispatch({ selection: { anchor, head: anchor + 7 }, userEvent: 'select' })
  deleteCharBackward(view)
  expect(view.state.doc.toString()).toBe(`${TABLE}\n\nAfter`)
  undo(view)
  expect(view.state.doc.toString()).toBe(`${TABLE}\n\nText\n\nAfter`)
  // As a mouse drags the text to the end.
  const changes = [
    { from: anchor, to: anchor + 7 },
    { from: view.state.doc.length, insert: '\nText' },
  ]
  view.dispatch({ changes, userEvent: 'move.drop' })
  expect(view.state.doc.toString()).toBe(`${TABLE}\n\nAfter\nText`)
})

test('several selections go at once, and a caret among them goes into its table', () => {
  const below = '\n\nText\n\nAfter'
  const doc = `${TABLE}${below}\n\n${TABLE}${below}`
  const at = TABLE.length + 1
  const next = doc.lastIndexOf(below) + 1
  const { range, cursor, create } = EditorSelection
  const remove = (...ranges: SelectionRange[]) => {
    const { view } = setup(doc, '', '')
    view.dispatch({ selection: create(ranges), userEvent: 'select' })
    deleteCharBackward(view)
    return view.state.doc.toString()
  }
  expect(remove(range(at, at + 7), range(next, next + 7))).toBe(
    `${TABLE}\n\nAfter\n\n${TABLE}\n\nAfter`,
  )
  expect(remove(cursor(at), range(next, next + 7))).toBe(doc)
  // Two that touch, and two that leave one gap.
  expect(remove(range(at, at + 3), range(at + 3, at + 7))).toBe(doc.replace('Text\n\n', ''))
  const { view } = setup(TABLE, '', '\n\n \nAfter')
  view.dispatch({ selection: create([range(at, at + 1), range(at + 2, at + 3)]) })
  deleteCharBackward(view)
  expect(view.state.doc.toString()).toBe(`${TABLE}\n\n After`)
})

test('a command that deletes the selected lines keeps an empty line below a table', () => {
  const { view } = setup(TABLE, '', '\n\nText\n\nAfter')
  const from = TABLE.length
  view.dispatch({ selection: { anchor: from + 1, head: from + 6 }, userEvent: 'select' })
  view.dispatch({ changes: { from, to: from + 7 }, userEvent: 'delete.line' })
  expect(view.state.doc.toString()).toBe(`${TABLE}\n\nAfter`)
})

test('redo of leaving a table goes below its empty line', () => {
  const { view, click, key } = setup(`${TABLE}\n|  |  |`, '', '')
  click(3, 0)
  key('Enter')
  const { head } = view.state.selection.main
  undo(view)
  redo(view)
  expect([view.state.doc.toString(), view.state.selection.main.head]).toEqual([`${TABLE}\n\n`, head])
})

test('undo of what was typed in plain Markdown shows the Markdown', async () => {
  const parent = document.body.appendChild(document.createElement('div'))
  const { view, setMode } = createEditor(parent, `${TABLE}\n\nEnd`)
  views.push(view)
  const cell = view.dom.querySelector("[data-row='1'][data-column='1']")!
  cell.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))
  setMode(false)
  view.focus()
  view.dispatch(view.state.replaceSelection('!'), { userEvent: 'input.type' })
  setMode(true)
  view.dispatch({ selection: { anchor: view.state.doc.length }, userEvent: 'select' })
  undo(view)
  await Promise.resolve()
  expect(view.state.doc.toString()).toBe(`${TABLE}\n\nEnd`)
  expect(document.activeElement).toBe(view.contentDOM)
  expect(view.dom.querySelector('.md-table')).toBeNull()
})

test('undo in plain Markdown goes back to the cell, also in Live Preview', async () => {
  const parent = document.body.appendChild(document.createElement('div'))
  const { view, setMode } = createEditor(parent, '| A | B | C |\n| - | - | - |\n| x |')
  views.push(view)
  const cell = view.dom.querySelector("[data-row='1'][data-column='1']")!
  cell.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))
  const area = document.activeElement as HTMLTextAreaElement
  area.value = 'q'
  area.dispatchEvent(new Event('input', { bubbles: true }))
  setMode(false)
  view.focus()
  undo(view)
  setMode(true)
  await Promise.resolve()
  expect(document.activeElement!.closest('.md-cell-editor')).not.toBeNull()
  expect(view.dom.querySelector<HTMLElement>('.md-active')!.dataset.column).toBe('1')
})

test('redo goes to the cell of its change from anywhere', async () => {
  const doc = '| A | B | C |\n| - | - | - |\n| x |'
  const { view, click, type, at, area } = setup(doc)
  click(1, 1)
  type('pear')
  undo(view)
  view.focus()
  view.dispatch({ selection: { anchor: view.state.doc.length }, userEvent: 'select' })
  redo(view)
  await Promise.resolve()
  expect([at(), area().value]).toEqual([[1, 1], 'pear'])
})

test('undo goes back into its cell when the application changes the text above at once', async () => {
  const above = 'Some words above the table'
  for (const [to, insert] of [[0, '!'], [above.length, '']] as const) {
    const { view, click, type, at, area } = setup(TABLE, `${above}\n\n`, '')
    const errors: unknown[] = []
    const write = EditorView.updateListener.of(({ transactions, view }) => {
      const annotations = Transaction.addToHistory.of(false)
      if (transactions.some((tr) => tr.isUserEvent('undo')))
        view.dispatch({ changes: { from: 0, to, insert }, annotations })
    })
    const sink = EditorView.exceptionSink.of((error) => errors.push(error))
    view.dispatch({ effects: StateEffect.appendConfig.of([write, sink]) })
    click(2, 1)
    type('13')
    view.focus()
    view.dispatch({ selection: { anchor: 0 }, userEvent: 'select' })
    await Promise.resolve()
    undo(view)
    await Promise.resolve()
    expect(view.state.doc.toString()).toBe(`${insert}${above.slice(to)}\n\n${TABLE}`)
    expect([at(), area().value, errors]).toEqual([[2, 1], '12', []])
  }
})

test('undo goes to where a new row or column came from, and redo to where it led', async () => {
  const steps: [number[], (table: ReturnType<typeof setup>) => void, number[]][] = [
    [[2, 1], ({ key }) => key('Tab'), [3, 0]],
    [[2, 1], ({ key }) => key('Enter'), [3, 1]],
    [[1, 1], ({ choose }) => choose('Row', 'Insert below'), [2, 1]],
    [[1, 1], ({ choose }) => choose('Column', 'Insert right'), [0, 2]],
    [[1, 1], ({ choose }) => choose('Column', 'Move left'), [1, 0]],
  ]
  for (const [[row, column], change, led] of steps) {
    const table = setup()
    const { view, click, at } = table
    click(row, column)
    change(table)
    const changed = view.state.doc.toString()
    expect(at()).toEqual(led)
    for (let again = 0; again < 2; again++) {
      undo(view)
      expect(at()).toEqual([row, column])
      view.focus()
      view.dispatch({ selection: { anchor: 0 }, userEvent: 'select' })
      redo(view)
      await Promise.resolve()
      expect([view.state.doc.toString(), at()]).toEqual([changed, led])
    }
  }
})

test('undo and redo of a row or a column go to its cell after others wrote in the row above', () => {
  for (const [part, label, led] of [
    ['Column', 'Insert left', [0, 1]],
    ['Column', 'Move left', [2, 0]],
    ['Column', 'Delete column', [2, 0]],
    ['Row', 'Delete row', [1, 1]],
  ] as const) {
    const { view, click, choose, at } = setup()
    const write = () => {
      const from = view.state.doc.toString().indexOf('Design') + 6
      const annotations = Transaction.addToHistory.of(false)
      view.dispatch({ changes: { from, insert: ' and more of it' }, annotations })
    }
    click(2, 1)
    choose(part, label)
    expect(at(), label).toEqual(led)
    write()
    undo(view)
    expect(at(), label).toEqual([2, 1])
    write()
    redo(view)
    expect(at(), label).toEqual(led)
  }
})

test('a listener of the application gets a redo before the caret that follows it', () => {
  // The history has another place for the caret, because the row doesn't have the cell.
  const { view, click, type } = setup('| A | B | C |\n| - | - | - |\n| x |')
  const seen: string[] = []
  view.dispatch({
    effects: StateEffect.appendConfig.of(
      EditorView.updateListener.of(({ docChanged, selectionSet, state }) => {
        if (docChanged) seen.push(state.doc.toString())
        else if (selectionSet) seen.push('caret')
      }),
    ),
  })
  click(1, 1)
  type('pear')
  undo(view)
  view.focus()
  view.dispatch({ selection: { anchor: 0 }, userEvent: 'select' })
  seen.length = 0
  redo(view)
  expect(seen).toEqual([view.state.doc.toString(), 'caret'])
})

test('redo shows the text that was changed as text, also from a cell', async () => {
  const { view, click, at } = setup(TABLE, 'Before\n\n', '')
  const from = view.state.doc.length - 2
  view.dispatch({ selection: { anchor: from }, userEvent: 'select' })
  view.dispatch({ changes: { from, insert: '3' }, userEvent: 'input.type' })
  view.dispatch({ selection: { anchor: 0 }, userEvent: 'select' })
  click(1, 1)
  undo(view)
  redo(view)
  await Promise.resolve()
  expect(at()).toBeNull()
  expect(view.dom.querySelector('.md-table')).toBeNull()
})

test('undo works after a program replaces the note right after typing in a cell', () => {
  const { view, click, type } = setup()
  const old = view.state.doc.toString()
  click(2, 1)
  type('13')
  view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: 'New' } })
  const annotations = Transaction.addToHistory.of(false)
  view.dispatch({ changes: { from: 3, insert: '!' }, annotations })
  undo(view)
  expect(view.state.doc.toString()).toBe(`${old}!`)
  redo(view)
  expect(view.state.doc.toString()).toBe('New!')
})

test('the note takes changes after undo and redo of a program that replaced it in two steps', () => {
  for (const next of ['shorter', '', '| a |\n| - |']) {
    const { view, click } = setup()
    const old = view.state.doc.toString()
    click(2, 1)
    view.dispatch({ changes: { from: 0, to: old.length } })
    view.dispatch({ changes: { from: 0, insert: next } })
    undo(view)
    expect(view.state.doc.toString()).toBe(old)
    redo(view)
    view.dispatch({ selection: { anchor: next.length }, userEvent: 'select' })
    view.dispatch({ changes: { from: next.length, insert: 'abc' }, userEvent: 'input.type' })
    expect(view.state.doc.toString()).toBe(`${next}abc`)
  }
})

test('undo works after someone else writes below a table that got shorter', () => {
  const { view, click, choose, at } = setup('| A | A long name |\n| - | - |\n|x|', '', '')
  click(1, 1)
  choose('Column', 'Delete column')
  const changes = { from: view.state.doc.length, insert: '\n\nMore' }
  view.dispatch({ changes, annotations: Transaction.addToHistory.of(false) })
  undo(view)
  expect(view.state.doc.toString()).toContain('A long name')
  expect(at()).not.toBeNull()
})

test('leaving a table is an undo step of its own, and stops when it is refused', () => {
  const doc = `${TABLE}\n|  |  |`
  const { view, click, key, at } = setup(doc, '', '')
  click(3, 0)
  key('Enter')
  view.dispatch(view.state.replaceSelection('Hi'), { userEvent: 'input.type' })
  undo(view)
  expect(view.state.doc.toString()).toBe(`${TABLE}\n\n`)
  undo(view)
  expect(view.state.doc.toString()).toBe(doc)
  view.dispatch({
    effects: StateEffect.appendConfig.of(EditorState.changeFilter.of(() => false)),
  })
  click(3, 0)
  key('Enter')
  expect([view.state.doc.toString(), at()]).toEqual([doc, [3, 0]])
})

test('a menu whose change makes the table something else gives the focus to the text', () => {
  const { view, click, choose } = setup(TABLE, '', '')
  const fence = EditorState.transactionFilter.of((tr) =>
    tr.isUserEvent('input.table')
      ? [tr, { changes: [{ from: 0, insert: '```\n' }], sequential: true }]
      : tr,
  )
  view.dispatch({ effects: StateEffect.appendConfig.of(fence) })
  click(1, 0)
  choose('Column', 'Insert right')
  expect(view.state.doc.line(1).text).toBe('```')
  expect(document.activeElement).toBe(view.contentDOM)
})

test('undo of a table edited as text shows its text', async () => {
  const { view, at: cell } = setup(TABLE, 'Before\n')
  view.focus()
  const at = view.state.doc.toString().indexOf('12') + 2
  view.dispatch({ selection: { anchor: at }, userEvent: 'select' })
  view.dispatch({ changes: { from: at, insert: '3' }, userEvent: 'input.type' })
  view.dispatch({ selection: { anchor: 0 }, userEvent: 'select' })
  undo(view)
  await Promise.resolve()
  expect(document.activeElement).toBe(view.contentDOM)
  expect(cell()).toBeNull()
  expect(view.contentDOM.textContent).toContain('| 12 |')
})

test('a menu goes on in its table when the application also changes the text above', () => {
  const { view, click, choose, at } = setup(TABLE, '')
  const add = EditorState.transactionFilter.of((tr) =>
    tr.docChanged ? [tr, { changes: { from: 0, insert: 'Note\n\n' } }] : tr,
  )
  view.dispatch({ effects: StateEffect.appendConfig.of(add) })
  click(1, 1)
  choose('Column', 'Insert left')
  expect(at()).toEqual([0, 1])
  expect(view.state.doc.toString()).toMatch(/^Note\n\n\| Task \|  \| Days \|/)
})

test('a menu gives the focus back when the application refuses its change', () => {
  const { view, click, choose, at } = setup()
  view.dispatch({
    effects: StateEffect.appendConfig.of(EditorState.changeFilter.of(() => false)),
  })
  click(1, 1)
  choose('Row', 'Delete row')
  expect(at()).toEqual([1, 1])
})

test('a change of columns that the application takes only in part changes nothing', () => {
  const { view, click, at } = setup()
  const doc = view.state.doc.toString()
  const body = doc.indexOf('\n')
  const keep = EditorState.changeFilter.of(() => [body, doc.length])
  view.dispatch({ effects: StateEffect.appendConfig.of(keep) })
  click(0, 1)
  view.dom.querySelector<HTMLElement>('.md-add-column')!.click()
  expect(view.state.doc.toString()).toBe(doc)
  expect(at()).toEqual([0, 1])
})

test('a change that the application refuses leaves the table, the cell and the focus', () => {
  const { view, click, type, key, at, area, text } = setup()
  const refuse = EditorState.changeFilter.of(() => false)
  view.dispatch({ effects: StateEffect.appendConfig.of(refuse) })
  click(2, 1)
  expect(key('Enter').defaultPrevented).toBe(true)
  type('12!')
  expect([at(), area().value]).toEqual([[2, 1], '12'])
  expect(text()).toBe(TABLE)
})

test('a table can be drawn again while a cell is in use', () => {
  const { view, click } = setup()
  click(1, 0)
  const table = noteOf(view.state).blocks.find(({ kind }) => kind === 'Table')!
  const dom = tableWidget(view.state, {}, table).toDOM(view)
  expect(dom.querySelector('textarea')!.value).toBe('**Design**')
})

test("another person's change takes the cell away, or leaves one that its row doesn't have", () => {
  const { view, click } = setup('| a | b |\n| - | - |\n| c | d |')
  const grid = () => {
    const node = noteOf(view.state).blocks.find(({ kind }) => kind === 'Table')!
    return readGrid(view.state, node)
  }
  click(1, 0)
  view.dispatch({ changes: removeColumn(view.state, grid(), 0) })
  expect(view.dom.querySelector('textarea')).toBeNull()
  const short = setup('| a | b | c |\n| - | - | - |\n| d |')
  short.click(1, 2)
  const node = noteOf(short.view.state).blocks.find(({ kind }) => kind === 'Table')!
  short.view.dispatch({
    changes: addColumn(short.view.state, readGrid(short.view.state, node), 1),
  })
  expect(short.at()).toEqual([1, 3])
  short.type('e')
  expect(short.text()).toBe('| a | b |  | c |\n| - | - | --- | - |\n| d |  |  | e |')
})

test('Enter keeps a row that has text in a cell which is not drawn', () => {
  const { click, key, text } = setup('| a |\n| - |\n|  | hidden |')
  click(1, 0)
  key('Enter')
  expect(text()).toBe('| a |\n| - |\n|  | hidden |\n|  |')
})

test('a new row is a line in a note with other line breaks', () => {
  const view = new EditorView({
    parent: document.body,
    state: EditorState.create({
      doc: `${TABLE}\n\nEnd`.replaceAll('\n', '\r\n'),
      extensions: [markdownEditor(module).extensions, EditorState.lineSeparator.of('\r\n')],
    }),
  })
  views.push(view)
  const add = view.dom.querySelector<HTMLElement>('.md-add-row')!
  add.click()
  expect(view.dom.querySelectorAll('tr')).toHaveLength(4)
  expect(view.state.sliceDoc()).toBe(`${TABLE}\n|  |  |\n\nEnd`.replaceAll('\n', '\r\n'))
})

test('a cell that its row does not have is made when something is typed in it', () => {
  const { click, type, text } = setup('a|b|c\n-|-|-\nx')
  click(1, 2)
  expect(text()).toBe('a|b|c\n-|-|-\nx')
  type('z')
  type('zz')
  expect(text()).toBe('a|b|c\n-|-|-\nx |  | zz |')
})

test('a read-only table can be read cell by cell, and not changed', () => {
  const view = new EditorView({
    parent: document.body,
    state: EditorState.create({
      doc: TABLE,
      extensions: [markdownEditor(module).extensions, EditorState.readOnly.of(true)],
    }),
  })
  views.push(view)
  const cell = view.dom.querySelector('td')!
  cell.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))
  expect(view.dom.querySelector('textarea')!.readOnly).toBe(true)
  const buttons = view.dom.querySelectorAll<HTMLElement>('.md-table-wrap button:not([hidden])')
  expect(Array.from(buttons, (node) => node.textContent)).toEqual(['Edit as text'])
})

test('any edit gives the table that was meant, and nothing else changes', { timeout: 60_000 }, () => {
  let seed = 3
  const next = (below: number) => {
    seed = (seed * 1103515245 + 12345) % 2147483648
    return Math.floor((seed / 2147483648) * below)
  }
  const pick = <T>(from: readonly T[]) => from[next(from.length)]
  const pieces = ['a', ' ', '|', '\\', '`', '*', '- ', '#', '> ', '```', '😀', '😁', '---', ':', '\t', '1. ', '[x]']
  const starts = [
    TABLE,
    'a|b\n-|-\nc|d\ne',
    '|a|b\n|:-:|-|\n||x\n|\n| y | z | hidden |',
    'one|\n-|\nx',
    'a | b\n-|-\n1 | path\\\\',
    '| Padded   |  b |\n  |:--------|---:|\n  | cell     |  1 |  ',
  ]
  const extensions = markdownEditor(module).extensions
  let state!: EditorState
  let model!: string[][]
  let aligns!: Align[]
  const table = () => noteOf(state).blocks.find(({ kind }) => kind === 'Table')!
  const grid = () => readGrid(state, table())
  const read = () => {
    const at = grid()
    return at.rows.map((_, row) =>
      Array.from({ length: at.columns }, (_, column) => cellText(state, at, row, column)),
    )
  }
  for (let step = 0; step < 4000; step++) {
    if (step % 40 === 0) {
      state = EditorState.create({ doc: `Top\n\n${pick(starts)}\n\nEnd`, extensions })
      model = read()
      aligns = alignments(state, table())
    }
    const at = grid()
    const row = next(model.length)
    const column = next(at.columns)
    let changes
    const kind = next(12)
    if (kind < 5) {
      const text = Array.from({ length: next(5) }, () => pick(pieces)).join('')
      changes = setCell(state, at, row, column, text, cellSpace(state, at, row, column))
      // A pipe that already has a backslash is the same text.
      model[row][column] = text.trim().replace(/(\\*)\|/g, (pipe, marks: string) =>
        marks.length % 2 ? pipe.slice(1) : pipe,
      )
    } else if (kind === 5) {
      changes = addRow(at, row)
      model.splice(row + 1, 0, Array(at.columns).fill(''))
    } else if (kind === 6 && row) {
      changes = removeRow(state, at, row)
      model.splice(row, 1)
    } else if (kind === 7 && row && row < model.length - 1) {
      changes = swapRows(state, at, row)
      ;[model[row], model[row + 1]] = [model[row + 1], model[row]]
    } else if (kind === 8 && at.columns < 6) {
      changes = addColumn(state, at, column)
      for (const cells of model) cells.splice(column + 1, 0, '')
      aligns.splice(column + 1, 0, null)
    } else if (kind === 9 && at.columns > 1 && !state.doc.toString().includes('hidden')) {
      changes = removeColumn(state, at, column)
      for (const cells of model) cells.splice(column, 1)
      aligns.splice(column, 1)
    } else if (kind === 10 && column < at.columns - 1) {
      changes = swapColumns(state, at, column)
      for (const cells of [...model, aligns])
        [cells[column], cells[column + 1]] = [cells[column + 1], cells[column]]
    } else if (kind === 11) {
      aligns[column] = pick(['left', 'center', 'right', null] as const)
      changes = alignColumn(state, at, column, aligns[column])
    } else continue
    const before = state.doc.toString()
    state = state.update({ changes }).state
    const after = `${JSON.stringify(before)}\n${JSON.stringify(state.doc.toString())}\n${kind}`
    expect(state.doc.toString()).toMatch(/^Top\n\n[^]*\n\nEnd$/)
    expect(read(), after).toEqual(model)
    expect(alignments(state, table()), after).toEqual(aligns)
  }
})
