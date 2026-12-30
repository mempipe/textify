import { afterEach, expect, test } from 'vitest'
import { redo, undo } from '@codemirror/commands'
import { EditorState } from '@codemirror/state'
import { EditorView } from '@codemirror/view'
import { hiddenLineLanding } from '../src/hidden-lines'
import { markdownEditor } from '../src/index'
import {
  addItem,
  addProperty,
  propertiesOf,
  removeItem,
  removeProperty,
  setText,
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
      (row) => row.querySelector('.md-property-name')!.textContent === name,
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
  expect(all('.md-property-yaml').map((node) => node.textContent)).toEqual([
    '  name: Ana',
    '*anchor',
  ])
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

test('properties are added and removed', () => {
  const { all, field, press, yaml, form } = setup('a: 1\n# about b\nb:\n  c: 2\nd: 3')
  const remove = (name: string) => {
    all('.md-property-name')
      .find((node) => node.textContent === name)!
      .nextElementSibling!.querySelector<HTMLElement>('button, textarea, input')!
      .focus()
    press('Remove property')
  }
  remove('b')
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
  remove('tags')
  press('Add property')
  name().value = 'Escaped'
  key(name(), 'Escape')
  expect(yaml()).not.toContain('Escaped')
  for (const name of ['a', 'd', 'e: f']) remove(name)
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
  all('.md-property-yaml')[0].click()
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

test("another person's change keeps the field that is in use", () => {
  const { view, field, type } = setup('a: one\nb: two')
  type('b', 'two!')
  const input = field('b')
  view.dispatch({ changes: { from: 4, insert: 'new: 1\n' } })
  expect(field('b')).toBe(input)
  expect(document.activeElement).toBe(input)
  type('b', 'two!!')
  expect(view.state.doc.toString()).toContain('new: 1\na: one\nb: two!!\n---')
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
  const shown = Array.from(view.dom.querySelectorAll<HTMLElement>('.md-properties button'))
    .filter((node) => !node.closest('[hidden]'))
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

test('any text comes back as it was typed, and nothing else changes', () => {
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
