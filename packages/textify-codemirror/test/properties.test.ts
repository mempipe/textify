import { afterEach, expect, test } from 'vitest'
import { redo, undo } from '@codemirror/commands'
import { type ChangeSpec, EditorState, StateEffect, Transaction } from '@codemirror/state'
import { EditorView, runScopeHandlers } from '@codemirror/view'
import { hiddenLineLanding } from '../src/hidden-lines'
import { markdownEditor } from '../src/index'
import {
  addItem,
  addProperty,
  propertiesOf,
  type Property,
  removeItem,
  removeProperty,
  setText,
  setType,
  type Type,
  typeOf,
} from '../src/properties'
import { createEditor, module } from './setup'

const views: EditorView[] = []
afterEach(() => {
  for (const view of views.splice(0)) view.destroy()
  document.body.replaceChildren()
})

function setup(frontmatter: string, body = '\n# Title\n\nText') {
  const parent = document.body.appendChild(document.createElement('div'))
  const { view, setMode } = createEditor(parent, `---\n${frontmatter}\n---\n${body}`)
  views.push(view)
  const all = <T extends HTMLElement = HTMLElement>(selector: string) =>
    Array.from(view.dom.querySelectorAll<T>(selector))
  const field = (name: string) => {
    const row = all('.md-property').find(
      (row) => row.querySelector('.md-property-name')?.textContent === name,
    )!
    return row.querySelector<HTMLInputElement>('.md-property-value :is(textarea, input)')!
  }
  return {
    view,
    setMode,
    all,
    field,
    /** The text between the marks. */
    yaml: () => /^---\n([^]*?)\n?---\n/.exec(view.state.doc.toString())![1],
    form: () => view.dom.querySelector('.md-properties'),
    type(name: string, value: string) {
      const input = field(name)
      input.focus()
      input.value = value
      input.dispatchEvent(new Event('input', { bubbles: true }))
    },
    press: (label: string) =>
      all('button')
        .find((node) => node.getAttribute('aria-label') === label || node.textContent === label)!
        .click(),
    /** Opens the menu of a name, and presses an item of it. */
    async choose(name: string, item: string) {
      all('.md-property-name').find((node) => node.textContent === name)!.click()
      await settled()
      all('.md-menu button').find((node) => node.textContent === item)!.click()
    },
    items: () => all('.md-property-item').map((item) => item.firstChild!.textContent),
  }
}
const key = (target: HTMLElement, key: string, init: KeyboardEventInit = {}) =>
  target.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...init }))
// Before CodeMirror measures, which jsdom can't.
const settled = () => Promise.resolve()

test('each value has the field that fits it', () => {
  const { all, items, field, form } = setup(
    [
      'title: Plan # why',
      'quoted: "a \\"b\\""',
      "single: 'it''s'",
      'done: true',
      'due: 2027-01-15',
      'never: 2027-02-31',
      'code: "2027-01-15"',
      'tags: [02-01, "x, y"]',
      'people:\n  - Ana\n  # and\n  - "Bo"',
      'about: |\n  Two\n\n    lines',
      'none:',
      'author:\n  name: Ana',
      'ref: *anchor',
    ].join('\n'),
  )
  expect(form()).not.toBeNull()
  const value = (name: string) => [field(name).type, field(name).value]
  expect(value('title')).toEqual(['textarea', 'Plan'])
  expect(value('quoted')).toEqual(['textarea', 'a "b"'])
  expect(value('single')).toEqual(['textarea', "it's"])
  expect(field('done').checked).toBe(true)
  expect(value('due')).toEqual(['date', '2027-01-15'])
  expect(value('never')).toEqual(['textarea', '2027-02-31'])
  expect(value('code')).toEqual(['textarea', '2027-01-15'])
  expect(items()).toEqual(['02-01', 'x, y', 'Ana', 'Bo'])
  expect(value('about')).toEqual(['textarea', 'Two\n\n  lines'])
  expect(value('none')).toEqual(['textarea', ''])
  expect(all('.md-property-pairs')[0].textContent).toBe('nameAna')
  expect(all('.md-property-yaml').map((node) => node.textContent)).toEqual(['*anchor'])
})

test('a mistake is only shown, and the properties around it can be edited', () => {
  const read = (frontmatter: string) =>
    propertiesOf(setup(frontmatter).view.state).map(({ name, value }) => [name, value.kind])
  for (const text of ['"One', "'One", '[One', '{a: "One'])
    expect(read(`a: ${text}\nb: 2`), text).toEqual([['a', 'yaml'], ['b', 'text']])
  for (const text of ['x: y', '@x', '"\\q"', '"x" y', '[x] y', '[x}', '1\n  c: 2', '|\n  x\n y'])
    expect(read(`a: ${text}\nb: 2`), text).toEqual([['a', 'yaml'], ['b', 'text']])
  expect(read('a: "One\n&two b: 2')).toEqual([['a', 'yaml'], ['b', 'text']])
  expect(read('a: "One\n? two\n: 3\nb: 2').at(-1)).toEqual(['b', 'text'])
  expect(read('a: "One\n? two\n: 3\nb: 2')).toHaveLength(4)
  // A quoted text can go on, so this is no mistake.
  expect(read('a: "One\n  b: 1"\nb: 2')).toEqual([['a', 'yaml'], ['b', 'text']])
})

test('typing writes only the value, and keeps the field', () => {
  const { field, type, yaml, view } = setup('# top\ntitle:  Plan # why\nabout: |-\n    One\nx: 1')
  const input = field('title')
  type('title', 'Plan: B')
  expect(yaml()).toBe('# top\ntitle:  "Plan: B" # why\nabout: |-\n    One\nx: 1')
  type('title', 'Plan B')
  expect(yaml()).toContain('title:  Plan B # why')
  type('title', '')
  expect(yaml()).toContain('title: # why')
  type('title', 'C')
  expect(yaml()).toContain('title: C # why')
  for (const text of ['D', 'D ', 'D e']) type('title', text)
  expect(yaml()).toContain('title: D e # why')
  type('about', 'One\n\ntwo')
  expect(yaml()).toContain('about: |-\n    One\n\n    two\nx: 1')
  for (const text of ['One', 'One\n', 'One\n2']) type('about', text)
  expect(yaml()).toContain('about: |-\n    One\n    2\nx: 1')
  type('about', '')
  expect(yaml()).toContain('about: |-\nx: 1')
  expect(field('title')).toBe(input)
  // What was typed in one go is undone in one.
  undo(view)
  expect(field('about').value).toBe('One')
})

test('a field changes to fit its value when the focus leaves it', async () => {
  const { field, type, view, yaml } = setup('a: x')
  type('a', 'true')
  expect(field('a').type).toBe('textarea')
  field('a').blur()
  await settled()
  expect(field('a').type).toBe('checkbox')
  field('a').click()
  expect(yaml()).toBe('a: false')
  type('a', '')
  view.dispatch({ changes: { from: 7, to: 12, insert: '2027-01-15' } })
  field('a').blur()
  await settled()
  expect(field('a').type).toBe('date')
})

test('a date is written once its year is complete, and removed when it is cleared', async () => {
  const { field, yaml } = setup('due: 2027-01-15')
  const input = field('due')
  const change = (value: string) => {
    input.value = value
    input.dispatchEvent(new Event('change', { bubbles: true }))
  }
  input.focus()
  change('0002-01-15')
  change('')
  expect(yaml()).toBe('due: 2027-01-15')
  change('2028-01-15')
  expect(yaml()).toBe('due: 2028-01-15')
  change('')
  input.blur()
  await settled()
  expect(yaml()).toBe('due:')
})

test('items are added and removed in the style of their list', async () => {
  const { field, press, yaml, items } = setup('tags:\nflow: [a] # c\nrows:\n- 1 # one\n- 2')
  const add = (name: string, text: string) => {
    field(name).value = text
    key(field(name), 'Enter')
  }
  add('tags', '02-01')
  add('tags', 'x, y')
  add('flow', 'no')
  add('rows', 'a, b')
  expect(yaml()).toBe('tags: [02-01, "x, y"]\nflow: [a, "no"] # c\nrows:\n- 1 # one\n- 2\n- a, b')
  press('Remove 02-01')
  press('Remove a')
  press('Remove 1')
  press('Remove 2')
  expect(yaml()).toBe('tags: ["x, y"]\nflow: ["no"] # c\nrows:\n- a, b')
  press('Remove a, b')
  key(field('flow'), 'Backspace')
  expect(yaml()).toBe('tags: ["x, y"]\nflow: [] # c\nrows: []')
  field('rows').focus()
  field('rows').value = ' left '
  field('rows').blur()
  await settled()
  expect(items()).toEqual(['x, y', 'left'])
})

test('the last item takes its comma with it', () => {
  const { press, yaml } = setup('a: [x,] # c\nb: [ y , z , ]')
  for (const item of ['x', 'z', 'y']) press(`Remove ${item}`)
  expect(yaml()).toBe('a: [] # c\nb: [ ]')
})

test('names below a name are shown with their texts, and other values as they are written', () => {
  const { all } = setup('a:\n  "b": \'c\' # d\n  e: f: g\nh:\n  "i": \'j\' # k\n  l: m n')
  expect(all('.md-property-yaml').map((node) => node.textContent)).toEqual([
    '  "b": \'c\' # d\n  e: f: g',
  ])
  expect(all('.md-property-pairs').map((node) => node.textContent)).toEqual(['ijlm n'])
})

test('a line that is not a property shows its text', () => {
  const { all } = setup('title:Plan')
  expect(all('.md-property-yaml').map((node) => node.textContent)).toEqual(['title:Plan'])
})

test('a property changes its type, and stays that type', async () => {
  const { choose, field, yaml, items, view } = setup(
    'a: Draft # why\ndone: true\ndue: 2027-01-15\ntags: [x, "y, z"] # t\nrows: # r\n  - 1\n  - 2',
  )
  await choose('a', 'List')
  expect(yaml()).toContain('a: [Draft] # why')
  expect(document.activeElement).toBe(field('a'))
  await choose('a', 'Checkbox')
  expect(yaml()).toContain('a: false # why')
  key(field('a'), 'z', { ctrlKey: true })
  key(field('a'), 'z', { ctrlKey: true })
  expect([field('a').type, field('a').value]).toEqual(['textarea', 'Draft'])
  expect(document.activeElement).toBe(field('a'))
  await choose('done', 'Text')
  await choose('due', 'Text')
  await choose('tags', 'Text')
  await choose('rows', 'Text')
  expect(yaml()).toBe(
    'a: Draft # why\ndone: "true"\ndue: "2027-01-15"\ntags: x, y, z # t\nrows: 1, 2 # r',
  )
  expect(field('done').type).toBe('textarea')
  await choose('due', 'Date')
  expect(yaml()).toContain('due: 2027-01-15')
  await choose('rows', 'List')
  expect(items()).toEqual(['1', '2'])
  expect(view.dom.querySelector('.md-menu')).toBeNull()
})

test('a text becomes a date only when someone picks a day', async () => {
  const { all, choose, field, yaml } = setup('a: Draft\nb: 1')
  await choose('a', 'Date')
  key(field('a'), 'Escape')
  expect([yaml(), field('a').type]).toEqual(['a: Draft\nb: 1', 'textarea'])
  await choose('a', 'Date')
  field('b').focus()
  await settled()
  expect([yaml(), field('a').type]).toEqual(['a: Draft\nb: 1', 'textarea'])
  await choose('a', 'Date')
  const [input] = all<HTMLInputElement>('.md-property-date-input')
  input.value = '2027-02-03'
  input.dispatchEvent(new Event('change', { bubbles: true }))
  expect([yaml(), field('a').type]).toEqual(['a: 2027-02-03\nb: 1', 'date'])
  expect(document.activeElement).toBe(field('a'))
})

test('a day that the application refuses leaves the text', async () => {
  const { view, all, choose, field, yaml } = setup('a: Draft')
  view.dispatch({
    effects: StateEffect.appendConfig.of(EditorState.changeFilter.of(() => false)),
  })
  await choose('a', 'Date')
  const [input] = all<HTMLInputElement>('.md-property-date-input')
  input.value = '2027-02-03'
  input.dispatchEvent(new Event('change', { bubbles: true }))
  expect([yaml(), field('a').type, field('a').value]).toEqual(['a: Draft', 'textarea', 'Draft'])
  expect(document.activeElement).toBe(field('a'))
})

test('a property gets another name, but not one that is taken', async () => {
  const { all, choose, field, yaml } = setup('a: 1\n"b": # c\n  d: 2')
  const rename = async (name: string, next: string, end = 'Enter') => {
    await choose(name, 'Rename')
    const [input] = all<HTMLInputElement>('.md-property-rename')
    input.value = next
    input.dispatchEvent(new Event('input', { bubbles: true }))
    key(input, end)
    return input
  }
  await rename('b', 'e: f')
  expect(yaml()).toBe('a: 1\n"e: f": # c\n  d: 2')
  await rename('a', 'x', 'Escape')
  const input = await rename('a', 'e: f')
  expect(input.getAttribute('aria-invalid')).toBe('true')
  input.blur()
  await settled()
  expect(yaml()).toBe('a: 1\n"e: f": # c\n  d: 2')
  await rename('a', 'z')
  expect(yaml()).toBe('z: 1\n"e: f": # c\n  d: 2')
  expect(document.activeElement).toBe(field('z'))
})

test('leaving a text that now is another type still opens the menu that was pressed', async () => {
  const { all, choose, field, type, yaml } = setup('a: x\nb: k')
  type('a', 'true')
  await choose('b', 'List')
  expect(field('a').type).toBe('checkbox')
  type('b', 'z')
  await choose('a', 'Text')
  expect(yaml()).toBe('a: "true"\nb: [k, z]')
  all('.md-property-name')[0].dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 }))
  await settled()
  key(document.activeElement as HTMLElement, 'Escape')
  expect(document.activeElement).toBe(all('.md-property-name')[0])
})

test('properties are added and removed', async () => {
  const { all, choose, field, press, yaml, form } = setup('a: 1\n# about b\nb:\n  c: 2\nd: 3')
  const remove = (name: string) => choose(name, 'Remove')
  await remove('b')
  expect(yaml()).toBe('a: 1\n# about b\nd: 3')
  expect(document.activeElement).toBe(field('d'))
  const name = () => all<HTMLInputElement>('.md-property-new')[0]
  const add = (text: string) => {
    press('Add property')
    name().value = text
    key(name(), 'Enter')
  }
  add('e: f')
  expect(yaml()).toBe('a: 1\n# about b\nd: 3\n"e: f":')
  expect(document.activeElement).toBe(field('e: f'))
  add('d')
  expect(yaml()).toBe('a: 1\n# about b\nd: 3\n"e: f":')
  expect(document.activeElement).toBe(field('d'))
  add('tags')
  field('tags').value = 'x'
  key(field('tags'), 'Enter')
  add('tags')
  expect(document.activeElement).toBe(field('tags'))
  await remove('tags')
  press('Add property')
  name().value = 'Escaped'
  key(name(), 'Escape')
  expect(yaml()).not.toContain('Escaped')
  for (const name of ['a', 'd', 'e: f']) await remove(name)
  expect(yaml()).toBe('# about b')
  expect(form()).not.toBeNull()
})

test('the caret in frontmatter shows its text', () => {
  const { view, press, form, setMode, all } = setup('a:\n  b: 1')
  press('Edit as text')
  expect(form()).toBeNull()
  expect(view.state.selection.main.head).toBe(4)
  view.dispatch({ selection: { anchor: view.state.doc.length } })
  expect(form()).not.toBeNull()
  all('.md-property-pairs')[0].click()
  expect(form()).toBeNull()
  view.dispatch({ selection: { anchor: view.state.doc.line(5).from } })
  // From the line below, the arrow key goes to the closing mark.
  expect(hiddenLineLanding(view.state, view.state.doc.line(5).from, 0, false)).toBe(
    view.state.doc.line(4).from,
  )
  setMode(false)
  expect(form()).toBeNull()
})

test('undo in a field goes back over what was typed in it, and keeps the form', () => {
  const { view, all, field, type, yaml, form, press } = setup('a: 1\ntags: [x]')
  type('a', '12')
  press('Remove x')
  key(field('a'), 'z', { ctrlKey: true })
  expect(yaml()).toBe('a: 12\ntags: [x]')
  key(field('a'), 'z', { ctrlKey: true })
  expect(yaml()).toBe('a: 1\ntags: [x]')
  expect(field('a').value).toBe('1')
  expect(form()).not.toBeNull()
  redo(view)
  expect(field('a').value).toBe('12')
  // Undoing what added the property takes its field away.
  press('Add property')
  const [name] = all<HTMLInputElement>('.md-property-new')
  name.value = 'b'
  key(name, 'Enter')
  key(field('b'), 'z', { ctrlKey: true })
  expect(document.activeElement).toBe(field('tags'))
})

test('the arrow keys go from field to field, and out to the note', () => {
  const { view, field, setMode } = setup('a: 1\ntags: [x]\nb: true\nc: 2')
  setMode(true)
  field('c').focus()
  const seen = [0, 1, 2].map(() => {
    key(document.activeElement as HTMLElement, 'ArrowUp')
    return document.activeElement
  })
  expect(seen).toEqual([field('b'), field('tags'), field('a')])
  field('c').focus()
  field('c').setSelectionRange(1, 1)
  key(field('c'), 'ArrowDown')
  expect(view.state.selection.main.head).toBe(view.state.doc.line(7).from)
})

test('an arrow key goes between the form and a table right below it', () => {
  const { view, field } = setup('a: 1', '| b |\n| - |\n')
  field('a').focus()
  key(field('a'), 'ArrowDown')
  expect(document.activeElement!.closest('.md-table-wrap')).not.toBeNull()
  key(document.activeElement as HTMLElement, 'ArrowUp')
  expect(document.activeElement).toBe(field('a'))
  expect(view.dom.querySelector('.md-table')).not.toBeNull()
})

test('the caret of an opened note is not under the form', async () => {
  const press = async (view: EditorView, key: string) => {
    view.focus()
    await settled()
    runScopeHandlers(view, new KeyboardEvent('keydown', { key }), 'editor')
    return view.state.doc.toString()
  }
  const { view, form } = setup('a: 1', '# Title\n')
  view.focus()
  expect(view.state.selection.main.head).toBe('---\na: 1\n---\n'.length)
  expect(view.contentDOM.querySelector('.md-h1')!.textContent).toBe('Title')
  expect(await press(view, 'Enter')).toBe('---\na: 1\n---\n\n# Title\n')
  expect(form()).not.toBeNull()
  // A table can be right below it too.
  expect(await press(setup('a: 1', '| b |\n| - |\n').view, 'Enter')).toBe('---\na: 1\n---\n| b |\n| - |\n\n')
  // Without a line that shows, the YAML does.
  const alone = createEditor(document.body, '---\na: 1\n---').view
  views.push(alone)
  alone.focus()
  expect(alone.dom.querySelector('.md-properties')).toBeNull()
})

test('Backspace below the form goes into it, and removes nothing', async () => {
  const { view, field, form } = setup('a: 1\nb: 2', '# Title')
  const doc = view.state.doc.toString()
  view.dispatch({ selection: { anchor: doc.indexOf('#') } })
  for (const init of [{}, { ctrlKey: true }]) {
    view.focus()
    runScopeHandlers(view, new KeyboardEvent('keydown', { key: 'Backspace', ...init }), 'editor')
    await settled()
    expect(document.activeElement).toBe(field('b'))
  }
  expect(view.state.doc.toString()).toBe(doc)
  expect(form()).not.toBeNull()
})

test('undo from the text goes back to the property, and keeps the form', async () => {
  const { view, type, field } = setup('a: 1')
  type('a', '2')
  view.focus()
  view.dispatch({ selection: { anchor: view.state.doc.length }, userEvent: 'select' })
  undo(view)
  await settled()
  expect(document.activeElement).toBe(field('a'))
  expect(field('a').value).toBe('1')
  // A change of the text is undone in the text.
  view.dispatch({ selection: { anchor: 6 }, userEvent: 'select' })
  view.dispatch({ changes: { from: 6, insert: 'x' }, userEvent: 'input' })
  undo(view)
  expect(view.dom.querySelector('.md-properties')).toBeNull()
})

test('a change that the application refuses leaves the field and the name', () => {
  const { view, all, field, type, press } = setup('a: 1')
  const refuse = EditorState.changeFilter.of(() => false)
  view.dispatch({ effects: StateEffect.appendConfig.of(refuse) })
  type('a', '12')
  expect(field('a').value).toBe('1')
  press('Add property')
  const [name] = all<HTMLInputElement>('.md-property-new')
  name.value = 'b'
  key(name, 'Enter')
  expect(name.value).toBe('b')
  expect(document.activeElement).toBe(name)
})

test('the undo that comes with shared text keeps the form', () => {
  const { view, type, form, field } = setup('a: 1')
  field('a').focus()
  const { head } = view.state.selection.main
  type('a', '2')
  view.dispatch({ selection: { anchor: head } })
  expect(form()).not.toBeNull()
})

test('undo and redo go to their property when the application changes one above at once', async () => {
  for (const stamp of ['1, and more', '', '1\nnew: x']) {
    const { view, type } = setup('updated: 12\ntitle: P\nplace: Rome', '\nText')
    let stamping = false
    const write = EditorView.updateListener.of(({ docChanged, view }) => {
      if (!docChanged || !stamping) return
      stamping = false
      const from = '---\nupdated: '.length
      const annotations = Transaction.addToHistory.of(false)
      view.dispatch({ changes: { from, to: from + 1, insert: stamp }, annotations })
    })
    view.dispatch({ effects: StateEffect.appendConfig.of(write) })
    type('place', 'Paris')
    for (const step of [undo, redo]) {
      view.focus()
      view.dispatch({ selection: { anchor: view.state.doc.length }, userEvent: 'select' })
      await Promise.resolve()
      stamping = true
      step(view)
      await Promise.resolve()
      expect(document.activeElement!.getAttribute('aria-label'), stamp).toBe('place')
      expect(stamping).toBe(false)
    }
  }
})

test('undo goes back to the property or the text of its change', () => {
  const { view, type, field, form } = setup('a: 1\nb: 2')
  const end = view.state.doc.length
  view.dispatch({ selection: { anchor: end } })
  view.dispatch({ changes: { from: end, insert: '!' }, selection: { anchor: end + 1 } })
  type('a', '3')
  type('b', '4')
  key(field('b'), 'z', { ctrlKey: true })
  expect(document.activeElement).toBe(field('b'))
  key(field('b'), 'z', { ctrlKey: true })
  expect(document.activeElement).toBe(field('a'))
  key(field('a'), 'z', { ctrlKey: true })
  expect(document.activeElement).toBe(view.contentDOM)
  expect(view.state.selection.main.head).toBe(end)
  expect(form()).not.toBeNull()
})

test('a form that comes over the caret of an opened note moves it', async () => {
  const { view, setMode, form } = setup('a: 1', '# Title')
  setMode(false)
  view.focus()
  expect(view.state.selection.main.head).toBe(0)
  setMode(true)
  await settled()
  expect(form()).not.toBeNull()
  expect(view.state.doc.lineAt(view.state.selection.main.head).text).toBe('# Title')
})

test('a new property is written once, also below broken YAML', () => {
  const { view, press, all } = setup('a: [1\n  b')
  press('Add property')
  const [name] = all<HTMLInputElement>('.md-property-new')
  name.value = 'c'
  key(name, 'Enter')
  expect(name.value).toBe('')
  expect(view.state.doc.toString().match(/^c:$/gm)).toHaveLength(1)
})

test('Live Preview goes back to the property whose change was undone in plain Markdown', async () => {
  const { view, setMode, type, field } = setup('a: 1\nb: 2')
  type('a', '3')
  setMode(false)
  view.focus()
  view.dispatch({ selection: { anchor: view.state.doc.length }, userEvent: 'select' })
  undo(view)
  setMode(true)
  await settled()
  expect(document.activeElement).toBe(field('a'))
  expect(field('a').value).toBe('1')
})

test('a control shows what the note has when the application refuses its change', () => {
  const { view, field, all } = setup('on: false\nday: 2027-01-15\ntags: [x]')
  view.dispatch({
    effects: StateEffect.appendConfig.of(EditorState.changeFilter.of(() => false)),
  })
  const change = (name: string, set: (input: HTMLInputElement) => void) => {
    const input = field(name) as unknown as HTMLInputElement
    set(input)
    input.dispatchEvent(new Event('change', { bubbles: true }))
    return input
  }
  expect(change('on', (input) => (input.checked = true)).checked).toBe(false)
  expect(change('day', (input) => (input.value = '2027-02-01')).value).toBe('2027-01-15')
  const [item] = all<HTMLInputElement>('.md-property-new-item')
  item.value = 'y'
  item.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
  expect(item.value).toBe('y')
})

test('properties are lines in a note with other line breaks', () => {
  const doc = '---\na:\n- x\nb: |\n  c\n---\n'
  const extensions = [markdownEditor(module).extensions, EditorState.lineSeparator.of('\r\n')]
  let state = EditorState.create({ doc: doc.replaceAll('\n', '\r\n'), extensions })
  const change = (edit: (properties: Property[]) => ChangeSpec) => {
    state = state.update({ changes: edit(propertiesOf(state)) }).state
  }
  change(([a]) => addItem(state, a, 'w'))
  change(([, b]) => setText(state, b, 'c\nd'))
  change(() => addProperty(state, 'e'))
  expect(state.sliceDoc()).toBe(
    '---\na:\n- x\n- w\nb: |\n  c\n  d\ne:\n---\n'.replaceAll('\n', '\r\n'),
  )
})

test("another person's change keeps the field that is in use", () => {
  const { view, field, type } = setup('a: one\nb: two')
  type('b', 'two!')
  const input = field('b')
  view.dispatch({ changes: { from: 4, insert: 'new: 1\n' } })
  expect(field('b')).toBe(input)
  expect(document.activeElement).toBe(input)
  type('b', 'two!!')
  expect(view.state.doc.toString()).toContain('new: 1\na: one\nb: two!!\n---')
  view.dispatch({ changes: { from: 4, to: 11 } })
  expect(view.state.doc.toString()).toContain('---\na: one\nb: two!!')
  expect(document.activeElement).toBe(input)
  view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: 'Gone' } })
  expect(view.state.doc.toString()).toBe('Gone')
})

test('a read-only note shows properties without changing them', () => {
  const extensions = [
    markdownEditor(module).extensions,
    EditorState.readOnly.of(true),
  ]
  const doc = '---\na: 1\ndone: true\ntags: [x]\n---\n'
  const view = new EditorView({
    parent: document.body,
    state: EditorState.create({ doc, extensions }),
  })
  views.push(view)
  const shown = Array.from(view.dom.querySelectorAll<HTMLButtonElement>('.md-properties button'))
    .filter((node) => !node.closest('[hidden]') && !node.disabled)
    .map((node) => node.textContent)
  expect(shown).toEqual(['Edit as text'])
  expect(view.dom.querySelector('textarea')!.readOnly).toBe(true)
  expect(view.dom.querySelector<HTMLInputElement>('[type=checkbox]')!.disabled).toBe(true)
})

// A small generator with a fixed seed, so a failure repeats.
function random(seed: number) {
  const next = (below: number) => {
    seed = (seed * 1103515245 + 12345) % 2147483648
    return Math.floor((seed / 2147483648) * below)
  }
  return { next, pick: <T>(from: readonly T[]) => from[next(from.length)] }
}

test('any text comes back as it was typed, and nothing else changes', { timeout: 60_000 }, () => {
  const { next, pick } = random(7)
  const pieces = [
    ...['a', 'B ', ' ', ': ', ':', '#', ' #', '"', "'", '\\', ',', '[', ']', '{', '}', '-', '- '],
    ...['---', '|', '>', '&', '*', '!', '%', '@', '`', '?', '? ', '~', 'true', 'no', '1', '😀'],
    ...['\n', '\n', '😁', '\t', '\u2028', 'é', '=', '2027-01-15', '<<', '.', '\ud800'],
  ]
  const text = () => Array.from({ length: next(5) }, () => pick(pieces)).join('')
  const frontmatter =
    '---\nplain: x # c\nfull: "x"\nhalf: \'x\'\nflow: [x, y] # c\nrows:\n  - x\n  - y # c\nlines: |\n  x\nend: z\n---\n'
  // Spaces before the first line have no place in a block of text.
  const firstLine = (typed: string) =>
    typed.replace(/^[ \t\n]+/, (space) => space.replace(/[^\n]/g, ''))
  let state = EditorState.create({ doc: `${frontmatter}\nText`, extensions: markdownEditor(module).extensions })
  const texts = () =>
    propertiesOf(state).map(({ name, value }) => [
      name,
      value.kind === 'list' ? value.items.map(({ text }) => text) : value.text,
    ])
  for (let step = 0; step < 3000; step++) {
    const before = texts()
    const properties = propertiesOf(state)
    const index = next(properties.length)
    const property = properties[index]
    const typed = text()
    let changes
    if (property.value.kind === 'list') {
      const items = before[index][1] as string[]
      if (next(3) < 1 && items.length) {
        const gone = next(items.length)
        changes = removeItem(property, gone)
        items.splice(gone, 1)
      } else {
        changes = addItem(state, property, typed)
        items.push(typed)
      }
    } else {
      expect(property.value.kind).not.toBe('yaml')
      changes = setText(state, property, typed)
      before[index][1] = property.value.kind === 'lines' ? firstLine(typed) : typed
    }
    state = state.update({ changes }).state
    expect(texts(), `${JSON.stringify(typed)} in ${property.name}`).toEqual(before)
    if (step % 10 === 0) {
      const list = propertiesOf(state)
      const property = pick(list)
      const type = pick(['text', 'date', 'checkbox', 'list'] as Type[])
      const day = type === 'date' ? '2028-02-29' : undefined
      const changed = state.update({ changes: setType(state, property, type, day)! }).state
      const after = propertiesOf(changed)
      const about = `${JSON.stringify(state.sliceDoc(property.from, property.to))} as ${type}`
      expect(typeOf(after[list.indexOf(property)]), about).toBe(type)
      expect(after.map(({ name }) => name), about).toEqual(list.map(({ name }) => name))
      const others = (of: typeof list, all: string) =>
        of.flatMap(({ name, from, to }) => (name === property.name ? [] : all.slice(from, to)))
      expect(others(after, changed.doc.toString()), about).toEqual(
        others(list, state.doc.toString()),
      )
    }
    if (step % 50 === 0) {
      const name = `n${step}${typed.trim()}`
      state = state.update({ changes: addProperty(state, name) }).state
      expect(propertiesOf(state).at(-1)!.name).toBe(name)
      state = state.update({ changes: removeProperty(propertiesOf(state).at(-1)!) }).state
      expect(texts()).toEqual(before)
    }
  }
  expect(state.doc.toString()).toMatch(/ # c\n[^]* # c\n/)
})
