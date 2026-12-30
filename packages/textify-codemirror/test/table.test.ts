import { afterEach, expect, test } from 'vitest'
import { EditorState } from '@codemirror/state'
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
  readGrid,
  removeColumn,
  removeRow,
  setCell,
  swapColumns,
  swapRows,
} from '../src/table-edit'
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
      const { row, column } = document.activeElement!.closest<HTMLElement>('[data-row]')?.dataset ?? {}
      return row === undefined ? null : [+row, +column!]
    },
    click(row: number, column: number) {
      cell(row, column).dispatchEvent(
        new MouseEvent('mousedown', { bubbles: true, cancelable: true }),
      )
    },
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
    press(label: string) {
      const button = view.dom.querySelector<HTMLButtonElement>(`[aria-label='${label}']`)!
      expect(button.disabled, label).toBe(false)
      button.click()
    },
    disabled: () =>
      Array.from(view.dom.querySelectorAll<HTMLButtonElement>('.md-actions :disabled'), (button) =>
        button.getAttribute('aria-label'),
      ),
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
  const action = () => document.activeElement!.getAttribute('aria-label')
  click(2, 1)
  key('Tab')
  expect(action()).toBe('Move row up')
  // The row can't move down, so that action is left out.
  key('ArrowRight')
  expect(action()).toBe('Add row below')
  key('ArrowLeft')
  expect(action()).toBe('Move row up')
  click(1, 0)
  key('F10', { altKey: true })
  expect(action()).toBe('Move row down')
  key('Escape')
  expect(view.state.selection.main.head).toBe(`Before\n\n${TABLE}\n`.length)
  expect(view.dom.querySelector('textarea')).toBeNull()
})

test('Tab from the cell to an action, and between actions, stays in the table', async () => {
  const { view, click, area } = setup()
  click(2, 1)
  // In a browser nothing has the focus yet when the cell has lost it.
  Object.defineProperty(document, 'activeElement', { value: document.body, configurable: true })
  const relatedTarget = view.dom.querySelector('.md-actions button')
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

test('the actions change rows and columns, and stay with the cell', () => {
  const { click, press, text, at, disabled } = setup()
  click(1, 0)
  expect(disabled()).toEqual(['Move row up', 'Move column left'])
  press('Move row down')
  expect(at()).toEqual([2, 0])
  press('Move column right')
  expect(at()).toEqual([2, 1])
  expect(text()).toBe('| Days | Task |\n| ---: | :--- |\n| 12 | Review |\n| 3 | **Design** |')
  press('Align center')
  press('Add column after')
  press('Add row below')
  expect(at()).toEqual([3, 2])
  expect(text()).toBe(
    '| Days | Task |  |\n| ---: | :---: | --- |\n| 12 | Review |  |\n| 3 | **Design** |  |\n|  |  |  |',
  )
  press('Remove row')
  press('Remove column')
  press('Align center')
  expect(at()).toEqual([2, 1])
  expect(text()).toBe('| Days | Task |\n| ---: | --- |\n| 12 | Review |\n| 3 | **Design** |')
  press('Remove column')
  expect(disabled()).toEqual(['Move row down', 'Move column left', 'Move column right', 'Remove column'])
  click(0, 0)
  expect(disabled()).toContain('Remove row')
})

test('undo in a cell is the undo of the note', () => {
  const { view, click, type, press, key, text } = setup()
  click(1, 1)
  type('4')
  press('Add row below')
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
  expect(cell.querySelector('textarea')!.readOnly).toBe(true)
  const groups = view.dom.querySelectorAll<HTMLElement>('.md-action-group')
  expect(Array.from(groups, ({ hidden }) => hidden)).toEqual([true, true])
})

test('any edit gives the table that was meant, and nothing else changes', () => {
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
