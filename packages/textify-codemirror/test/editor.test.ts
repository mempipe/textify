import { afterEach, expect, onTestFinished, test } from 'vitest'
import {
  cursorCharLeft,
  cursorCharRight,
  deleteCharBackward,
  deleteCharForward,
  redo,
  undo,
} from '@codemirror/commands'
import { EditorSelection, EditorState, StateEffect, Transaction } from '@codemirror/state'
import { EditorView } from '@codemirror/view'
import { hiddenLineLanding } from '../src/hidden-lines'
import {
  fileListHost,
  type HostFile,
  markdownEditor,
  type MarkdownHost,
  type WikiResolution,
} from '../src/index'
import { createEditor, module } from './setup'

const editors: ReturnType<typeof createEditor>[] = []
function setup(source: string, files: readonly HostFile[] = []) {
  const editor = createEditor(
    document.body.appendChild(document.createElement('div')),
    source,
    undefined,
    fileListHost(files),
  )
  editors.push(editor)
  return editor
}
afterEach(() => {
  editors.forEach(({ view }) => view.destroy())
  editors.length = 0
  document.body.replaceChildren()
})

test('preview hides closed emphasis away from the cursor without rewriting Markdown', () => {
  const source = 'Active line\n\nA **bold** idea'
  const editor = setup(source)
  expect(editor.view.state.doc.toString()).toBe(source)
  expect(editor.view.contentDOM.textContent).toBe('Active lineA bold idea')
  editor.view.dispatch({ selection: { anchor: source.indexOf('bold') } })
  expect(editor.view.contentDOM.textContent).toContain('**bold**')
  expect(editor.view.state.doc.toString()).toBe(source)
})

test('a freshly opened note shows formatted until the user moves the caret or edits', () => {
  const source = '# Title with **bold**\n\nBody'
  const { view } = setup(source)
  expect(view.state.selection.main.head).toBe(0)
  expect(view.contentDOM.textContent).toBe('Title with boldBody')
  view.dispatch({ selection: { anchor: 0 }, userEvent: 'select' })
  expect(view.contentDOM.textContent).toBe('# Title with boldBody')
})

test('Delete in an opened note shows what it changed', () => {
  const { view } = setup('**bold** text')
  deleteCharForward(view)
  expect(view.contentDOM.textContent).toBe('*bold** text')
})

test('a code block at the caret of an opened note shows its fences when the text has the focus', () => {
  const { view } = setup('```js\ncode\n```\n')
  expect(view.contentDOM.textContent).toBe('code')
  view.focus()
  expect(view.contentDOM.textContent).toBe('```jscode```')
})

test('a caret reveals only its containing inline construct, leaving same-line siblings formatted', () => {
  const source = 'Start\n**bold** *soft* `code` [label](https://example.invalid)'
  const { view } = setup(source)
  for (const [word, shown] of [
    ['bold', '**bold** soft code label'],
    ['soft', 'bold *soft* code label'],
    ['code', 'bold soft `code` label'],
    ['label', 'bold soft code [label](https://example.invalid)'],
  ]) {
    view.dispatch({ selection: { anchor: source.indexOf(word) + 1 } })
    expect(view.contentDOM.textContent).toBe('Start' + shown)
    expect(view.state.doc.toString()).toBe(source)
  }
})

test('a caret reveals a construct it touches; nonempty selection overlap is half-open', () => {
  const source = 'Start\n**bold** then [link](url) and `code`'
  const { view } = setup(source)
  const from = source.indexOf('[link]'),
    to = from + '[link](url)'.length
  for (const [position, reveals] of [
    [from - 1, false],
    [from, true],
    [to, true],
    [to + 1, false],
  ] as const) {
    view.dispatch({ selection: { anchor: position } })
    expect(view.contentDOM.textContent).toBe(
      'Startbold then ' + (reveals ? '[link](url)' : 'link') + ' and code',
    )
  }
  for (const [anchor, head, reveals] of [
    [from - 2, from, false],
    [to, to + 2, false],
    [from - 1, from + 1, true],
    [to - 1, to + 1, true],
  ] as const) {
    for (const selection of [
      { anchor, head },
      { anchor: head, head: anchor },
    ]) {
      view.dispatch({ selection })
      expect(view.contentDOM.textContent).toBe(
        'Startbold then ' + (reveals ? '[link](url)' : 'link') + ' and code',
      )
      expect(view.state.doc.toString()).toBe(source)
    }
  }
})

test('nested constructs reveal independently, or together when the caret is inside both', () => {
  const source = 'Start\n**outer *inner* end** and `sibling`'
  const { view } = setup(source)
  view.dispatch({ selection: { anchor: source.indexOf('outer') + 1 } })
  expect(view.contentDOM.textContent).toBe('Start**outer inner end** and sibling')
  view.dispatch({ selection: { anchor: source.indexOf('inner') + 1 } })
  expect(view.contentDOM.textContent).toBe('Start**outer *inner* end** and sibling')
  // A caret on the inner construct's edge touches it, so it reveals along with its container.
  view.dispatch({ selection: { anchor: source.indexOf('*inner') } })
  expect(view.contentDOM.textContent).toBe('Start**outer *inner* end** and sibling')
  expect(view.state.doc.toString()).toBe(source)
})

test('partial forward/backwards multiline selection reveals only overlapping spans on its endpoint lines', () => {
  const source = 'Start\n**before** and *selected start*\n`selected end` and [after](url)'
  const editor = setup(source),
    { view } = editor
  const from = source.indexOf('selected start') + 3,
    to = source.indexOf('selected end') + 4
  for (const selection of [
    { anchor: from, head: to },
    { anchor: to, head: from },
  ]) {
    view.dispatch({ selection })
    expect(view.contentDOM.textContent).toBe(
      'Startbefore and *selected start*`selected end` and after',
    )
    const document = view.state.doc,
      selected = view.state.selection
    editor.setMode(false)
    editor.setMode(true)
    expect(view.state.doc).toBe(document)
    expect(view.state.selection.eq(selected)).toBe(true)
    expect(view.contentDOM.textContent).toBe(
      'Startbefore and *selected start*`selected end` and after',
    )
  }
})

test('inline selection ending at a construct start leaves that construct formatted in either direction', () => {
  const source = 'Start\n**bold**\n*italic*\n`code`\nEnd'
  const { view } = setup(source)
  view.dispatch({ selection: { anchor: source.indexOf('**'), head: source.indexOf('`code`') } })
  expect(view.contentDOM.textContent).toContain('**bold***italic*code')
  view.dispatch({ selection: { anchor: source.indexOf('`code`') + 6, head: source.indexOf('**') } })
  expect(view.contentDOM.textContent).toContain('**bold***italic*`code`')
  view.dispatch({ selection: { anchor: 0 } })
  expect(view.contentDOM.textContent).toBe('StartbolditaliccodeEnd')
  expect(view.state.doc.toString()).toBe(source)
})

test('same view and document preserve reversed selection and history across repeated mode switches', () => {
  const source = 'Start\n**bold** and [label](https://example.invalid)\nEnd'
  const editor = setup(source),
    { view } = editor
  const dom = view.dom,
    initialDoc = view.state.doc
  view.dispatch({ selection: { anchor: 12, head: 4 } })
  const selection = view.state.selection
  editor.setMode(false)
  expect(view.state.doc).toBe(initialDoc)
  expect(view.state.selection.eq(selection)).toBe(true)
  expect(view.dom).toBe(dom)
  expect(view.contentDOM.textContent).toContain('**bold** and [label](https://example.invalid)')
  view.dispatch({ changes: { from: 0, insert: 'New ' }, selection: { anchor: 4 } })
  editor.setMode(true)
  editor.setMode(false)
  editor.setMode(true)
  expect(view.state.doc.toString()).toBe('New ' + source)
  expect(undo(view)).toBe(true)
  expect(view.state.doc.toString()).toBe(source)
  editor.setMode(false)
  expect(redo(view)).toBe(true)
  expect(view.state.doc.toString()).toBe('New ' + source)
})

test('character movement into and through hidden delimiters reveals source without losing a position', () => {
  const source = 'Start\n**bold**\nEnd'
  const { view } = setup(source)
  view.dispatch({ selection: { anchor: 5 } })
  expect(cursorCharRight(view)).toBe(true)
  expect(view.state.selection.main.head).toBe(6)
  expect(view.contentDOM.textContent).toBe('Start**bold**End')
  for (let pos = 7; pos <= 14; pos++) {
    cursorCharRight(view)
    expect(view.state.selection.main.head).toBe(pos)
  }
  cursorCharLeft(view)
  expect(view.state.selection.main.head).toBe(13)
  expect(view.state.doc.toString()).toBe(source)
})

test('a task checkbox ticks the source, and does nothing in a read-only document', () => {
  const source = 'Intro\n\n- [ ] ship it\n'
  const open = (readOnly: boolean) => {
    const view = new EditorView({
      state: EditorState.create({
        doc: source,
        extensions: [markdownEditor(module).extensions, EditorState.readOnly.of(readOnly)],
      }),
      parent: document.body.appendChild(document.createElement('div')),
    })
    onTestFinished(() => view.destroy())
    return { view, box: view.contentDOM.querySelector<HTMLInputElement>('.md-task-checkbox')! }
  }

  const editable = open(false)
  editable.box.click()
  expect(editable.view.state.doc.toString()).toBe('Intro\n\n- [x] ship it\n')

  // A viewer's tick would otherwise show on their screen and nowhere else.
  const locked = open(true)
  locked.box.click()
  expect(locked.view.state.doc.toString()).toBe(source)
  expect(locked.box.checked).toBe(false)
})

test('an editor without its own history leaves undo to its host', () => {
  const view = new EditorView({
    state: EditorState.create({
      doc: 'text',
      extensions: markdownEditor(module, { history: false }).extensions,
    }),
    parent: document.body.appendChild(document.createElement('div')),
  })
  onTestFinished(() => view.destroy())
  view.dispatch({ changes: { from: 0, insert: 'New ' } })
  expect(undo(view)).toBe(false)
  expect(view.state.doc.toString()).toBe('New text')
})

test("another person's changes leave my caret and what it shows alone", () => {
  const source = '# Title\n\nMy **bold** text\n\nTheir line'
  const { view } = setup(source)
  const text = () => view.contentDOM.textContent
  const theirs = (at: string, insert: string) =>
    view.dispatch({
      changes: { from: view.state.doc.toString().indexOf(at), insert },
      annotations: Transaction.remote.of(true),
    })
  // I haven't touched the note, so its title stays formatted.
  theirs('Their', '**New** ')
  expect(text()).toBe('TitleMy bold textNew Their line')

  view.dispatch({ selection: { anchor: source.indexOf('bold') + 2 } })
  theirs('# Title', '```js\ncode\n```\n\n')
  theirs('Their', '| a |\n| - |\n\n')
  expect(text()).toContain('My **bold** text')
  const { head } = view.state.selection.main
  expect(view.state.sliceDoc(head - 2, head + 2)).toBe('bold')

  const fresh = setup(view.state.doc.toString()).view
  fresh.dispatch({ selection: view.state.selection })
  expect(view.contentDOM.innerHTML).toBe(fresh.contentDOM.innerHTML)
})

test('ticking a task in an untouched note leaves its title formatted', () => {
  const { view } = setup('# Title\n\n- [ ] ship it')
  view.contentDOM.querySelector<HTMLInputElement>('.md-task-checkbox')!.click()
  expect(view.state.doc.toString()).toBe('# Title\n\n- [x] ship it')
  expect(view.contentDOM.textContent).toMatch(/^Title/)
})

test('typing across formatting boundaries, undo and redo keep the exact edited source', () => {
  const source = 'Start\nA **bold** and *soft* idea\nEnd'
  const { view } = setup(source)
  const from = source.indexOf('bold') + 2,
    to = source.indexOf('soft') + 2
  view.dispatch({ selection: { anchor: from, head: to } })
  view.dispatch(view.state.replaceSelection('edited'))
  expect(view.state.doc.toString()).toBe(source.slice(0, from) + 'edited' + source.slice(to))
  undo(view)
  expect(view.state.doc.toString()).toBe(source)
  redo(view)
  expect(view.state.doc.toString()).toBe(source.slice(0, from) + 'edited' + source.slice(to))
})

test('headings, quotes, lists, nested marks, inline code and titled links format and reveal', () => {
  const source =
    'Start\n\n# Heading\n\n> Quote\n\n- Item\n\n1. Ordered\n\n***both*** and ``a ` b`` and [**label**](https://example.invalid "title")'
  const { view } = setup(source)
  expect(view.contentDOM.querySelector('.md-h1')?.textContent).toBe('Heading')
  expect(view.contentDOM.querySelector('.md-quote')?.textContent).toBe('Quote')
  expect(view.contentDOM.querySelector('.md-list-marker')?.textContent).toBe('•')
  expect(view.contentDOM.textContent).toContain('both and a ` b and label')
  view.dispatch({ selection: { anchor: source.indexOf('both') + 1 } })
  expect(view.contentDOM.textContent).toContain('***both*** and a ` b and label')
  expect(view.state.doc.toString()).toBe(source)
})

test.each([
  '**unfinished',
  '[broken](url',
  '![**image**](https://example.invalid/image.png)',
  '[[note|]]',
  '~single tilde~',
  '![[sales.csv#]]',
  '![[note.md|caption]]',
  '![[#chart]]',
  '![[sales.csv#chart:mrr]]',
  '<div>\n**html**\n</div>',
  '`multi\nline`',
  '**multi\nline**',
  '[multi\nline](url)',
])('unsupported or malformed syntax stays literal and editable: %s', (text) => {
  const source = 'Start\n\n' + text
  const { view } = setup(source)
  expect(view.contentDOM.textContent).toBe(source.replaceAll('\n', ''))
  view.dispatch({ selection: { anchor: source.length } })
  view.dispatch(view.state.replaceSelection(' edited'))
  expect(view.state.doc.toString()).toBe(source + ' edited')
  undo(view)
  expect(view.state.doc.toString()).toBe(source)
})

test('all selection ranges, including a second cursor, reveal their touched lines', () => {
  const { view } = setup('Start\n**bold**\n*soft*\n`code`')
  view.dispatch({
    selection: EditorSelection.create([EditorSelection.cursor(7), EditorSelection.cursor(17)]),
  })
  expect(view.contentDOM.textContent).toContain('**bold***soft*')
})

test('task checkboxes toggle exactly one marker character and preserve selection/history across modes', () => {
  const source = 'Start\n\n- [ ] **first task**\n- [x] second task\n- [X] third task'
  const editor = setup(source),
    { view } = editor
  view.dispatch({ selection: { anchor: source.indexOf('first task') + 3 } })
  const selection = view.state.selection
  const inputs = view.contentDOM.querySelectorAll<HTMLInputElement>('input[type=checkbox]')
  expect(inputs).toHaveLength(3)
  expect(Array.from(inputs, (n) => n.checked)).toEqual([false, true, true])
  expect(inputs[0].getAttribute('aria-label')).toContain('first task')
  const changes: { from: number; to: number; insert: string }[] = []
  view.dispatch({
    effects: StateEffect.appendConfig.of(
      EditorView.updateListener.of((update) => {
        update.changes.iterChanges((from, to, _fromB, _toB, insert) => {
          changes.push({ from, to, insert: insert.toString() })
        })
      }),
    ),
  })
  inputs[0].click()
  const marker = source.indexOf('[ ]')
  expect(changes).toEqual([{ from: marker + 1, to: marker + 2, insert: 'x' }])
  expect(view.state.doc.toString()).toBe(
    source.slice(0, marker + 1) + 'x' + source.slice(marker + 2),
  )
  expect(view.state.selection.eq(selection)).toBe(true)
  editor.setMode(false)
  expect(view.contentDOM.querySelector('input')).toBeNull()
  expect(undo(view)).toBe(true)
  expect(view.state.doc.toString()).toBe(source)
  editor.setMode(true)
  expect(redo(view)).toBe(true)
  expect(view.contentDOM.querySelector<HTMLInputElement>('input')?.checked).toBe(true)
  view.contentDOM.querySelectorAll<HTMLInputElement>('input')[1].click()
  expect(view.state.doc.toString()).toContain('- [ ] second task')
  undo(view)
  expect(view.state.doc.toString()).toContain('- [x] second task')
})

test('a task prose caret keeps its checkbox while its inline constructs reveal independently', () => {
  const source = 'Start\n\n- [ ] **first** and [link](url)\n- [x] second\n- [?] unknown'
  const { view } = setup(source)
  for (const word of ['first', 'link']) {
    view.dispatch({ selection: { anchor: source.indexOf(word) + 1 } })
    expect(view.contentDOM.querySelectorAll('input')).toHaveLength(2)
    expect(view.contentDOM.textContent).not.toContain('[ ]')
    expect(view.contentDOM.textContent).toContain(
      word === 'first' ? '**first** and link' : 'first and [link](url)',
    )
    expect(view.contentDOM.textContent).toContain('- [?] unknown')
    expect(view.state.doc.toString()).toBe(source)
  }
})

test.each(['- [ ]', '*  [x]', '+\t[X]', '1. [ ]', '2)  [X]'])(
  'task prefix %s is one unit with closed caret endpoints and half-open selection overlap',
  (prefix) => {
    const source = `Start\n\n${prefix} task prose\n\nEnd`
    const editor = setup(source),
      { view } = editor
    const from = source.indexOf(prefix),
      bracket = source.indexOf('['),
      to = bracket + 3,
      listEnd = from + prefix.slice(0, prefix.indexOf('[')).trim().length,
      prose = source.indexOf('task prose')
    const check = (reveals: boolean) => {
      expect(view.contentDOM.querySelectorAll('input')).toHaveLength(reveals ? 0 : 1)
      expect(view.contentDOM.querySelector('.md-list-marker')).toBeNull()
      expect(view.contentDOM.textContent).toBe('Start' + (reveals ? prefix : '') + ' task proseEnd')
      expect(view.state.doc.toString()).toBe(source)
    }
    for (let position = from; position <= to; position++) {
      view.dispatch({ selection: { anchor: position } })
      check(true)
    }
    // Exact after-] must reveal the full unit; one position later is outside.
    view.dispatch({ selection: { anchor: to } })
    check(true)
    view.dispatch({ selection: { anchor: to + 1 } })
    check(false)
    for (const [anchor, head, reveals] of [
      [from, from + 1, true],
      [listEnd, bracket, true],
      [bracket, bracket + 1, true],
      [from - 1, from, false],
      [to, to + 1, false],
      [prose + 1, prose + 5, false],
    ] as const) {
      for (const selection of [
        { anchor, head },
        { anchor: head, head: anchor },
      ]) {
        view.dispatch({ selection })
        check(reveals)
        const document = view.state.doc,
          selected = view.state.selection,
          dom = view.dom
        editor.setMode(false)
        expect(view.contentDOM.textContent).toBe(source.replaceAll('\n', ''))
        editor.setMode(true)
        expect(view.state.doc).toBe(document)
        expect(view.state.selection.eq(selected)).toBe(true)
        expect(view.dom).toBe(dom)
        check(reveals)
      }
    }
    view.dispatch({ selection: { anchor: prose + 2 } })
    const selection = view.state.selection
    const checked = prefix.includes('[x]') || prefix.includes('[X]')
    const changes: { from: number; to: number; insert: string }[] = []
    view.dispatch({
      effects: StateEffect.appendConfig.of(
        EditorView.updateListener.of((update) => {
          update.changes.iterChanges((from, to, _fromB, _toB, insert) => {
            changes.push({ from, to, insert: insert.toString() })
          })
        }),
      ),
    })
    view.contentDOM.querySelector<HTMLInputElement>('input')?.click()
    const stateCharacter = checked ? ' ' : 'x'
    expect(changes).toEqual([{ from: bracket + 1, to: bracket + 2, insert: stateCharacter }])
    expect(view.state.doc.toString()).toBe(
      source.slice(0, bracket + 1) + stateCharacter + source.slice(bracket + 2),
    )
    expect(view.state.selection.eq(selection)).toBe(true)
    expect(undo(view)).toBe(true)
    expect(view.state.doc.toString()).toBe(source)
    expect(redo(view)).toBe(true)
    expect(view.state.doc.toString()).toBe(
      source.slice(0, bracket + 1) + stateCharacter + source.slice(bracket + 2),
    )
  },
)

test('task toggles derive the current marker position after preceding text moves', () => {
  const source = 'Start\n\n- [X] moved task\n- [?] unsupported\n- [x]'
  const { view } = setup(source)
  view.dispatch({ changes: { from: 0, insert: 'Prefix ' }, selection: { anchor: 0 } })
  view.contentDOM.querySelector<HTMLInputElement>('input')?.click()
  expect(view.state.doc.toString()).toBe('Prefix ' + source.replace('[X]', '[ ]'))
  undo(view)
  expect(view.state.doc.toString()).toBe('Prefix ' + source)
  expect(view.contentDOM.textContent).toContain('- [?] unsupported- [x]')
})

test.each(['-', '*', '+'])('unordered %s reveals only for its own marker range', (bullet) => {
  const source = `Start\n\n${bullet} item prose\n\nEnd`
  const editor = setup(source),
    { view } = editor
  const from = source.indexOf(bullet),
    to = from + 1,
    prose = source.indexOf('item prose')
  for (const [position, reveals] of [
    [from, true],
    [to, false],
    [prose + 2, false],
  ] as const) {
    view.dispatch({ selection: { anchor: position } })
    expect(view.contentDOM.querySelectorAll('.md-list-marker')).toHaveLength(reveals ? 0 : 1)
    expect(view.contentDOM.textContent).toBe(`Start${reveals ? bullet : '•'} item proseEnd`)
    expect(view.state.doc.toString()).toBe(source)
  }
  for (const [anchor, head, reveals] of [
    [prose + 1, prose + 5, false],
    [from - 1, from, false],
    [to, to + 1, false],
    [from, to, true],
    [from - 1, prose + 2, true],
  ] as const) {
    for (const selection of [
      { anchor, head },
      { anchor: head, head: anchor },
    ]) {
      view.dispatch({ selection })
      expect(view.contentDOM.textContent).toBe(`Start${reveals ? bullet : '•'} item proseEnd`)
      expect(view.state.selection.main.anchor).toBe(selection.anchor)
      expect(view.state.selection.main.head).toBe(selection.head)
      expect(view.state.doc.toString()).toBe(source)
    }
  }
  view.dispatch({ selection: { anchor: prose + 5, head: prose + 1 } })
  const document = view.state.doc,
    selected = view.state.selection,
    dom = view.dom
  editor.setMode(false)
  editor.setMode(true)
  expect(view.state.doc).toBe(document)
  expect(view.state.selection.eq(selected)).toBe(true)
  expect(view.dom).toBe(dom)
  const replacement = bullet === '+' ? '-' : '+'
  view.dispatch({ selection: { anchor: from, head: to } })
  view.dispatch(view.state.replaceSelection(replacement))
  expect(view.state.doc.toString()).toBe(source.slice(0, from) + replacement + source.slice(to))
  expect(undo(view)).toBe(true)
  expect(view.state.doc.toString()).toBe(source)
  expect(redo(view)).toBe(true)
  expect(view.state.doc.toString()).toBe(source.slice(0, from) + replacement + source.slice(to))
})

test('nested bullets and task prefixes stay rendered for prose and reveal independently at their markers', () => {
  const source =
    'Start\n\n- parent\n  * child prose\n  + [ ] task prose\n\n1. ordered prose\n> quote prose\n# heading prose'
  const { view } = setup(source)
  for (const word of ['child prose', 'task prose']) {
    view.dispatch({ selection: { anchor: source.indexOf(word) + 2 } })
    expect(view.contentDOM.textContent).toContain('• parent  • child prose   task prose')
    expect(view.contentDOM.querySelectorAll('input')).toHaveLength(1)
  }
  view.dispatch({ selection: { anchor: source.indexOf('* child') } })
  expect(view.contentDOM.textContent).toContain('• parent  * child prose   task prose')
  view.dispatch({ selection: { anchor: source.indexOf('+ [ ]') } })
  expect(view.contentDOM.textContent).toContain('• parent  • child prose  + [ ] task prose')
  expect(view.contentDOM.querySelector('input')).toBeNull()
  view.dispatch({ selection: { anchor: source.indexOf('[ ]') + 1 } })
  expect(view.contentDOM.textContent).toContain('• parent  • child prose  + [ ] task prose')
  expect(view.contentDOM.querySelector('input')).toBeNull()
  for (const word of ['ordered prose', 'quote prose', 'heading prose']) {
    view.dispatch({ selection: { anchor: source.indexOf(word) + 2 } })
    expect(view.contentDOM.textContent).toContain(
      word === 'ordered prose'
        ? '1. ordered prose'
        : word === 'quote prose'
          ? '> quote prose'
          : '# heading prose',
    )
  }
  expect(view.state.doc.toString()).toBe(source)
})

for (const [unsupported, supported, checked] of [
  ['- [?] unknown', '- [ ] real task', false],
  ['- [] empty brackets', '- [x] real task', true],
  ['- [-] dash', '- **supported**', null],
] as const) {
  test.each([false, true])(
    `unsupported list item keeps supported siblings formatted: ${unsupported}, reversed=%s`,
    (reversed) => {
      const items = reversed ? [supported, unsupported] : [unsupported, supported]
      const source = 'Start\n\n' + items.join('\n')
      const { view } = setup(source)
      expect(view.contentDOM.textContent).toContain(unsupported)
      if (checked === null) {
        expect(view.contentDOM.querySelector('.md-strong')?.textContent).toBe('supported')
      } else {
        const inputs = view.contentDOM.querySelectorAll<HTMLInputElement>('input[type=checkbox]')
        expect(inputs).toHaveLength(1)
        expect(inputs[0].checked).toBe(checked)
      }
      expect(view.state.doc.toString()).toBe(source)
      const end = source.indexOf(unsupported) + unsupported.length
      view.dispatch({ selection: { anchor: end } })
      view.dispatch(view.state.replaceSelection(' edited'))
      expect(view.state.doc.toString()).toBe(source.slice(0, end) + ' edited' + source.slice(end))
      expect(view.contentDOM.textContent).toContain(unsupported + ' edited')
      expect(undo(view)).toBe(true)
      expect(view.state.doc.toString()).toBe(source)
    },
  )
}

test('task toggles use current relative prefix bytes after spacing and absolute positions change', () => {
  const source = 'Start\n\n* [X] moved task'
  const editor = setup(source),
    { view } = editor
  editor.setMode(false)
  const bracket = source.indexOf('[')
  view.dispatch({
    changes: [
      { from: 0, insert: 'Prefix ' },
      { from: bracket, insert: '  ' },
    ],
    selection: { anchor: 0 },
  })
  const moved = 'Prefix ' + source.slice(0, bracket) + '  ' + source.slice(bracket)
  expect(view.contentDOM.textContent).toBe(moved.replaceAll('\n', ''))
  editor.setMode(true)
  const before = view.state.selection
  expect(view.contentDOM.querySelectorAll('input')).toHaveLength(1)
  expect(view.contentDOM.querySelector('.md-list-marker')).toBeNull()
  view.contentDOM.querySelector<HTMLInputElement>('input')?.click()
  expect(view.state.doc.toString()).toBe(moved.replace('[X]', '[ ]'))
  expect(view.state.selection.eq(before)).toBe(true)
  expect(undo(view)).toBe(true)
  expect(view.state.doc.toString()).toBe(moved)
  expect(undo(view)).toBe(true)
  expect(view.state.doc.toString()).toBe(source)
})

test('a local image renders in place of its syntax and keeps the image while its line is active', () => {
  const source = 'Start\n\nSee ![A field sketch](./sketch.svg "Sketch") here'
  const editor = setup(source)
  const image = () => editor.view.contentDOM.querySelector('img.md-image')
  expect(editor.view.contentDOM.textContent).toBe('StartSee  here')
  expect(image()?.getAttribute('src')).toBe('./sketch.svg')
  expect(editor.view.contentDOM.querySelector('.md-image-below')).toBeNull()
  expect(image()?.getAttribute('alt')).toBe('A field sketch')
  editor.view.dispatch({ selection: { anchor: source.indexOf('here') } })
  expect(editor.view.contentDOM.textContent).toBe(
    'StartSee ![A field sketch](./sketch.svg "Sketch") here',
  )
  expect(image()?.getAttribute('src')).toBe('./sketch.svg')
  // While its source shows, the image sits after the line's text, on a visual line of its own.
  const below = editor.view.contentDOM.querySelector('.md-image-below')!
  expect(below.contains(image())).toBe(true)
  const line = below.closest('.cm-line')!
  expect(line.textContent!.endsWith(' here')).toBe(true)
  const here = Array.from(line.childNodes).find((node) => node.textContent?.includes('here'))!
  expect(here.compareDocumentPosition(below) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  editor.setMode(false)
  expect(image()).toBeNull()
  expect(editor.view.state.doc.toString()).toBe(source)
})

test.each(['https://example.invalid/a.png', '//example.invalid/a.png', 'data:image/png;base64,AA'])(
  'an image at %s stays literal so the preview never fetches remote content',
  (url) => {
    const source = `Start\n\n![remote](${url})`
    const { view } = setup(source)
    expect(view.contentDOM.querySelector('img')).toBeNull()
    expect(view.contentDOM.textContent).toBe(`Start![remote](${url})`)
  },
)

const files: HostFile[] = [
  { path: 'Field guide.md', text: 'Look for the small detail.\nWrite down why it mattered.' },
  { path: 'reports/Q1.md', text: 'Quarter one.' },
  { path: 'field-sketch.svg', url: './assets/field-sketch.svg' },
  { path: 'data/sales.csv' },
]

test.each([
  ['[[Field guide]]', 'Field guide'],
  ['[[field GUIDE]]', 'field GUIDE'],
  ['[[Field guide#Habits]]', 'Field guide#Habits'],
  ['[[#Heading]]', 'Heading'],
  ['[[Field guide|the guide]]', 'the guide'],
  ['[[Field guide#Habits|the habits]]', 'the habits'],
  ['[[reports/Q1]]', 'reports/Q1'],
])(
  'wiki link %s shows its display text and reveals its source for an inner caret',
  (wiki, shown) => {
    const source = `Start\n\nSee ${wiki} now`
    const { view } = setup(source, files)
    expect(view.contentDOM.textContent).toBe(`StartSee ${shown} now`)
    expect(view.contentDOM.querySelector('.md-wiki-missing')).toBeNull()
    expect(view.contentDOM.querySelector('.md-wiki')?.textContent).toBe(shown)
    view.dispatch({ selection: { anchor: source.indexOf(wiki) + 1 } })
    expect(view.contentDOM.textContent).toBe(`Start${source.slice(6).replaceAll('\n', '')}`)
    expect(view.state.doc.toString()).toBe(source)
  },
)

test('a wiki link with no matching file is marked unresolved', () => {
  const { view } = setup('Start\n\nSee [[unresolved-note]] now', files)
  expect(view.contentDOM.querySelector('.md-wiki-missing')?.textContent).toBe('unresolved-note')
})

test('a wiki link keeps its inner text literal rather than formatting it', () => {
  const { view } = setup('Start\n\n[[**wiki**]]', files)
  expect(view.contentDOM.textContent).toBe('Start**wiki**')
  expect(view.contentDOM.querySelector('.md-strong')).toBeNull()
})

test('wiki embeds render by file type and keep their widget while the line is active', () => {
  const source =
    'Start\n\n![[Field guide]]\n\n![[sales.csv#chart]]\n\n![[field-sketch.svg]]\n\n![[nowhere]]'
  const { view } = setup(source, files)
  const cards = () =>
    Array.from(view.contentDOM.querySelectorAll('.md-embed'), (card) => card.textContent)
  expect(cards()).toEqual([
    'Embed · Field guide.mdLook for the small detail.Write down why it mattered.',
    'data/sales.csvchart',
    'Unresolved embed: nowhere',
  ])
  expect(view.contentDOM.querySelector('img.md-image')?.getAttribute('src')).toBe(
    './assets/field-sketch.svg',
  )
  expect(view.contentDOM.textContent).toBe('Start' + cards().join(''))
  view.dispatch({ selection: { anchor: source.indexOf('sales') } })
  expect(view.contentDOM.textContent).toContain('![[sales.csv#chart]]data/sales.csv')
  expect(cards()).toHaveLength(3)
  expect(view.state.doc.toString()).toBe(source)
})

test.each([
  ['# ![[note.md]] heading', '![[note.md]] heading'],
  ['use `[[y]]` and `![[x]]` here', 'use [[y]] and ![[x]] here'],
  ['*![[note.md]] and* text', '![[note.md]] and text'],
])('wiki syntax in %s stays literal while its surroundings format', (text, shown) => {
  const { view } = setup('Start\n\n' + text, files)
  expect(view.contentDOM.textContent).toBe('Start' + shown)
  expect(view.contentDOM.querySelector('.md-wiki, .md-wiki-missing, .md-embed')).toBeNull()
})

test('strikethrough hides its marks away from the caret and reveals them for an inner caret', () => {
  const source = 'Start\n\nA ~~gone~~ word'
  const { view } = setup(source)
  expect(view.contentDOM.textContent).toBe('StartA gone word')
  expect(view.contentDOM.querySelector('.md-strike')?.textContent).toBe('gone')
  view.dispatch({ selection: { anchor: source.indexOf('gone') + 1 } })
  expect(view.contentDOM.textContent).toBe('StartA ~~gone~~ word')
  view.dispatch({ selection: { anchor: source.indexOf('word') } })
  expect(view.contentDOM.textContent).toBe('StartA gone word')
})

test.each([
  ['===', 'md-h1'],
  ['---', 'md-h2'],
])(
  'an underlined heading hides its %s line until the caret is on the heading',
  (underline, cls) => {
    const source = `Start\n\n**Bold** title\n${underline}\n\nAfter`
    const { view } = setup(source)
    expect(view.contentDOM.textContent).toBe('StartBold titleAfter')
    expect(view.contentDOM.querySelector(`.${cls}`)?.textContent).toBe('Bold title')
    expect(view.contentDOM.querySelector('.md-strong')?.textContent).toBe('Bold')
    for (const anchor of [source.indexOf('title'), source.indexOf(underline) + 1]) {
      view.dispatch({ selection: { anchor } })
      expect(view.contentDOM.textContent).toBe(`StartBold title${underline}After`)
    }
    view.dispatch({ selection: { anchor: source.length } })
    expect(view.contentDOM.textContent).toBe('StartBold titleAfter')
    expect(view.state.doc.toString()).toBe(source)
  },
)

test('a fenced code block hides its fences until the caret enters it and never formats its text', () => {
  const source =
    'Start\n\n```js\nconst a = 1 // **not bold** | [[not wiki]]\nconst b = 2\n```\n\nAfter'
  const { view } = setup(source)
  const codeLines = () =>
    Array.from(view.contentDOM.querySelectorAll('.md-codeblock'), (line) => line.textContent)
  expect(codeLines()).toEqual(['const a = 1 // **not bold** | [[not wiki]]', 'const b = 2'])
  expect(view.contentDOM.querySelector('.md-strong, .md-wiki, .md-wiki-missing')).toBeNull()
  expect(view.contentDOM.textContent).not.toContain('```')
  view.dispatch({ selection: { anchor: source.indexOf('const b') } })
  expect(codeLines()).toEqual([
    '```js',
    'const a = 1 // **not bold** | [[not wiki]]',
    'const b = 2',
    '```',
  ])
  view.dispatch({ selection: { anchor: source.length } })
  expect(view.contentDOM.textContent).not.toContain('```')
  expect(view.state.doc.toString()).toBe(source)
})

test('an unclosed fence keeps its opening fence visible', () => {
  const { view } = setup('Start\n\n```\nstill typing')
  expect(
    Array.from(view.contentDOM.querySelectorAll('.md-codeblock'), (line) => line.textContent),
  ).toEqual(['```', 'still typing'])
})

test('an indented code block is styled as code without formatting its text', () => {
  const { view } = setup('Start\n\n    **raw** code\n\nAfter')
  expect(
    Array.from(view.contentDOM.querySelectorAll('.md-codeblock'), (line) => line.textContent),
  ).toEqual(['    **raw** code'])
  expect(view.contentDOM.querySelector('.md-strong')).toBeNull()
})

test('a hidden opening fence joins its code line, leaving the blank line above reachable', () => {
  const source = 'Start\n\n```js\nconst a = 1\n```\n\nAfter'
  const { view } = setup(source)
  const blank = view.state.doc.line(2)
  const fence = view.state.doc.line(3)
  expect(view.lineBlockAt(blank.from)).toMatchObject({ from: blank.from, to: blank.to })
  expect(view.lineBlockAt(fence.to + 1).from).toBe(fence.from)
  const line = view.contentDOM.querySelector('.md-codeblock')
  expect(line?.textContent).toBe('const a = 1')
  expect(line?.classList.contains('md-codeblock-first')).toBe(true)
  expect(line?.classList.contains('md-codeblock-last')).toBe(true)
})

test('a fenced code block at the start of the document can hide its fences', () => {
  const { view } = setup('```js\nconst a = 1\n```\n\nAfter')
  view.dispatch({ selection: { anchor: view.state.doc.length } })
  expect(view.contentDOM.textContent).toBe('const a = 1After')
})

test('vertical motion into a block with hidden fences lands on the fence it crosses', () => {
  const source = 'Start\n\n```js\nconst a = 1\nconst b = 2\n```\n\nAfter'
  const { view } = setup(source)
  const at = (text: string) => source.indexOf(text)
  const open = view.state.doc.line(3)
  const close = view.state.doc.line(6)
  const blankAbove = view.state.doc.line(2).from
  const blankBelow = view.state.doc.line(7).from
  view.dispatch({ selection: { anchor: blankAbove } })
  expect(hiddenLineLanding(view.state, blankAbove, at('const a') + 3, true)).toBe(open.from)
  view.dispatch({ selection: { anchor: blankBelow } })
  expect(hiddenLineLanding(view.state, blankBelow, at('const b') + 3, false)).toBe(close.from)
  // Already inside the block, or not entering one, keeps normal motion.
  view.dispatch({ selection: { anchor: at('const a') } })
  expect(hiddenLineLanding(view.state, at('const a'), at('const b'), true)).toBeNull()
  view.dispatch({ selection: { anchor: 0 } })
  expect(hiddenLineLanding(view.state, 0, blankAbove, true)).toBeNull()
})

test('a column past the fence length lands at the end of the fence line', () => {
  const source = 'Start line\n```\nx\n```'
  const { view } = setup(source)
  const fence = view.state.doc.line(2)
  expect(hiddenLineLanding(view.state, 8, source.indexOf('x'), true)).toBe(fence.to)
})

test('a block whose fences are visible keeps normal vertical motion', () => {
  const source = 'Start\n\n```\nstill typing'
  const { view } = setup(source)
  expect(hiddenLineLanding(view.state, 6, source.indexOf('still'), true)).toBeNull()
})

test('moving up into an underlined heading lands on its hidden underline first', () => {
  const source = 'Start\n\nTitle text\n---\n\nAfter'
  const { view } = setup(source)
  const underline = view.state.doc.line(4)
  const blankBelow = view.state.doc.line(5).from
  const blankAbove = view.state.doc.line(2).from
  view.dispatch({ selection: { anchor: blankBelow } })
  expect(hiddenLineLanding(view.state, blankBelow, source.indexOf('text'), false)).toBe(
    underline.from,
  )
  // Real vertical motion at column 0 targets the very start of the heading line.
  expect(hiddenLineLanding(view.state, blankBelow, view.state.doc.line(3).from, false)).toBe(
    underline.from,
  )
  // Moving down reaches the heading text first, which is already a visible line.
  view.dispatch({ selection: { anchor: blankAbove } })
  expect(hiddenLineLanding(view.state, blankAbove, source.indexOf('Title'), true)).toBeNull()
})

test.each([
  ['with the caret in it', '---\ntitle: Field notes\ntags: [a, b]\n---', 5],
  ['between other marks', '+++\ntitle = "Field notes"\n+++', 40],
])(
  'leading frontmatter stays literal while the body formats: %s',
  (_, frontmatter, anchor) => {
    const source = `${frontmatter}\n\n**Body** text`
    const { view } = setup(source)
    view.dispatch({ selection: { anchor } })
    expect(view.contentDOM.textContent).toBe(frontmatter.replaceAll('\n', '') + 'Body text')
    expect(view.contentDOM.querySelector('.md-h1, .md-h2')).toBeNull()
    expect(view.contentDOM.querySelector('.md-strong')?.textContent).toBe('Body')
    expect(hiddenLineLanding(view.state, source.length, frontmatter.length - 1, false)).toBeNull()
  },
)

test('frontmatter has colors for its keys, marks and comments, and keeps its text', () => {
  const frontmatter = '---\ntitle: "A **b**" # why\ntags:\n  - [a, b]\n---'
  const source = `${frontmatter}\n\n---\n\nkey: value`
  const { view, setMode } = setup(source)
  const texts = (selector: string) =>
    Array.from(view.contentDOM.querySelectorAll(selector), (node) => node.textContent)
  const expectColors = () => {
    expect(texts('.md-frontmatter')).toEqual(frontmatter.split('\n'))
    expect(texts('.md-frontmatter-key')).toEqual(['title', 'tags'])
    expect(texts('.md-frontmatter-mark')).toEqual(
      ['---', ':', '# why', ':', '-', '[', ',', ']', '---'],
    )
  }
  view.dispatch({ selection: { anchor: 0 }, userEvent: 'select' })
  expectColors()
  view.dispatch({ selection: { anchor: source.indexOf('A **b**') } })
  expectColors()
  setMode(false)
  expect(texts('[class*=md-frontmatter]')).toEqual([])
})

test('only a closed frontmatter at the very start counts as frontmatter', () => {
  const later = 'Intro\n\n---\ntitle\n---\n\nAfter'
  const { view } = setup(later)
  view.dispatch({ selection: { anchor: later.length } })
  expect(view.contentDOM.querySelector('.md-h2')?.textContent).toBe('title')
  const unclosed = '---\n\n**bold**'
  const editor = setup(unclosed)
  expect(editor.view.contentDOM.querySelector('.md-strong')?.textContent).toBe('bold')
})

const TABLE = [
  '| Note | Status | Links |',
  '| :--- | :---: | ---: |',
  '| [[Field guide]] | **kept** | 2 |',
  '| A \\| pipe | ~~gone~~ |',
].join('\n')

const tableCells = (view: EditorView) =>
  Array.from(view.contentDOM.querySelectorAll('table.md-table tr'), (row) =>
    Array.from(row.children, (cell) => cell.textContent),
  )

test('a stray pipe no longer keeps its sentence literal', () => {
  const { view } = setup('Start\n\nA **bold** idea | with a pipe')
  expect(view.contentDOM.querySelector('.md-strong')?.textContent).toBe('bold')
})

test('a table renders with alignment and formatted cells while the caret is outside it', () => {
  const source = `Start\n\n${TABLE}\n\nAfter`
  const { view } = setup(source, files)
  expect(tableCells(view)).toEqual([
    ['Note', 'Status', 'Links'],
    ['Field guide', 'kept', '2'],
    ['A | pipe', 'gone', ''],
  ])
  const cells = view.contentDOM.querySelectorAll<HTMLElement>('table.md-table th')
  expect(Array.from(cells, (cell) => cell.dataset.align)).toEqual(['left', 'center', 'right'])
  expect(view.contentDOM.querySelector('table .md-wiki')?.textContent).toBe('Field guide')
  expect(view.contentDOM.querySelector('table .md-strong')?.textContent).toBe('kept')
  expect(view.contentDOM.querySelector('table .md-strike')?.textContent).toBe('gone')
  expect(view.contentDOM.textContent).not.toContain('| :---')
  expect(view.state.doc.toString()).toBe(source)
})

test('entering a table shows its styled source with formatted cells', () => {
  const source = `Start\n\n${TABLE}\n\nAfter`
  const { view } = setup(source, files)
  view.dispatch({ selection: { anchor: source.indexOf('Status') } })
  expect(view.contentDOM.querySelector('table.md-table')).toBeNull()
  const lines = Array.from(view.contentDOM.querySelectorAll('.md-table-line'), (line) => ({
    header: line.classList.contains('md-table-header'),
    divider: line.classList.contains('md-table-divider'),
    text: line.textContent,
  }))
  expect(lines.map(({ header, divider }) => [header, divider])).toEqual([
    [true, false],
    [false, true],
    [false, false],
    [false, false],
  ])
  expect(lines[1].text).toBe('| :--- | :---: | ---: |')
  expect(view.contentDOM.querySelectorAll('.md-table-pipe').length).toBeGreaterThan(0)
  expect(view.contentDOM.querySelector('.md-strong')?.textContent).toBe('kept')
})

test('the styled-source table mode never renders a table and can switch back', () => {
  const source = `Start\n\n${TABLE}\n\nAfter`
  const editor = setup(source, files)
  editor.setTableMode('source')
  expect(editor.view.contentDOM.querySelector('table.md-table')).toBeNull()
  expect(editor.view.contentDOM.querySelectorAll('.md-table-line')).toHaveLength(4)
  editor.setTableMode('rendered')
  expect(editor.view.contentDOM.querySelector('table.md-table')).not.toBeNull()
})

test('rows are padded or trimmed to the header, and empty cells stay empty', () => {
  const source = 'Start\n\na | b\n--- | ---\n|  | y | extra\nonly'
  const { view } = setup(source)
  expect(tableCells(view)).toEqual([
    ['a', 'b'],
    ['', 'y'],
    ['only', ''],
  ])
})

test('clicking a rendered cell edits its Markdown in place, and takes the caret along', () => {
  const source = `Start\n\n${TABLE}\n\nAfter`
  const { view } = setup(source, files)
  const cell = view.contentDOM.querySelectorAll('table.md-table tr')[1].children[1]
  cell.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))
  const area = view.contentDOM.querySelector('.md-cell-editor textarea') as HTMLTextAreaElement
  expect(area.value).toBe('**kept**')
  expect(document.activeElement).toBe(area)
  const { head } = view.state.selection.main
  expect(source.slice(0, head).endsWith('**kept** ')).toBe(true)
})

test.each([
  ['a secondary press', [2]],
  ['a repeated primary press', [0, 0]],
])('%s that moves no caret does not steer a later one', async (_, buttons) => {
  const source = `Start\n\n${TABLE}\n\nAfter`
  const { view } = setup(source, files)
  const after = source.indexOf('After')
  view.focus()
  view.dispatch({ selection: { anchor: after } })
  // jsdom has no layout, so pin the press to one position and record which lines get measured.
  const measured: number[] = []
  view.posAtCoords = (() => after) as typeof view.posAtCoords
  view.coordsAtPos = ((pos: number) => {
    measured.push(pos)
    return { left: 0, right: 0, top: 0, bottom: 0 }
  }) as typeof view.coordsAtPos
  // CodeMirror checks whether a press lands inside the selection, which jsdom cannot measure.
  if (!Range.prototype.getClientRects) {
    Range.prototype.getClientRects = () => [] as unknown as DOMRectList
    onTestFinished(() => {
      delete (Range.prototype as Partial<Range>).getClientRects
    })
  }
  const frames = async () => {
    for (let frame = 0; frame < 3; frame++) await new Promise(requestAnimationFrame)
  }
  const line = view.contentDOM.lastElementChild!
  let selection = view.state.selection
  for (const button of buttons) {
    selection = view.state.selection
    line.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true, button }))
    document.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, button }))
    await frames()
  }
  expect(view.state.selection).toBe(selection)
  measured.length = 0
  const cell = view.contentDOM.querySelectorAll('table.md-table tr')[1].children[1]
  cell.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))
  view.dispatch({ selection: { anchor: 0 }, userEvent: 'select.pointer' })
  await frames()
  expect(measured).not.toContain(after)
})

test('vertical motion into a rendered table lands on its first or last row', () => {
  const source = `Start\n\n${TABLE}\n\nAfter`
  const { view } = setup(source)
  const first = view.state.doc.line(3)
  const last = view.state.doc.line(6)
  const blankAbove = view.state.doc.line(2).from
  const blankBelow = view.state.doc.line(7).from
  view.dispatch({ selection: { anchor: blankAbove } })
  expect(hiddenLineLanding(view.state, blankAbove, first.from, true)).toBe(first.from)
  view.dispatch({ selection: { anchor: blankBelow } })
  expect(hiddenLineLanding(view.state, blankBelow, last.to, false)).toBe(last.from)
  // Real motion jumps a block widget entirely, so its target lands on the far side.
  expect(hiddenLineLanding(view.state, blankBelow, blankAbove, false)).toBe(last.from)
  view.dispatch({ selection: { anchor: blankAbove } })
  expect(hiddenLineLanding(view.state, blankAbove, blankBelow, true)).toBe(first.from)
})

test('a table nested in a quote or list keeps its styled source', () => {
  const { view } = setup('Start\n\n> | a |\n> |---|\n> | 1 |')
  expect(view.contentDOM.querySelector('table.md-table')).toBeNull()
  expect(view.contentDOM.querySelectorAll('.md-table-line')).toHaveLength(3)
})

test('Source mode shows a table as plain text', () => {
  const editor = setup(`Start\n\n${TABLE}`)
  editor.setMode(false)
  expect(editor.view.contentDOM.querySelector('table, .md-table-line')).toBeNull()
})

test('a footnote reference and its definition render, without the mark that starts them', () => {
  const source = 'Start\n\nNote[^1] here, but [^2] has no note.\n\n[^1]: The **footnote**.'
  const { view } = setup(source)
  expect(view.contentDOM.textContent).toBe(
    'StartNote[1] here, but [^2] has no note.[1]: The footnote.',
  )
  expect(view.contentDOM.querySelectorAll('.md-footnote-ref')).toHaveLength(1)
  expect(view.contentDOM.querySelector('.md-footnote-def .md-footnote-label')?.textContent).toBe(
    '[1]:',
  )
  expect(view.contentDOM.querySelector('.md-footnote-def .md-strong')?.textContent).toBe('footnote')
  view.dispatch({ selection: { anchor: source.indexOf('^1]') } })
  expect(view.contentDOM.textContent).toContain('Note[^1] here')
  view.dispatch({ selection: { anchor: source.length } })
  expect(view.contentDOM.textContent).toContain('[^1]: The footnote.')
  expect(view.state.doc.toString()).toBe(source)
})

test('reference links render only when their definition exists', () => {
  const source = [
    'Start',
    '',
    'See [the docs][ref], [Ref][] and [ref], but not [nope][missing] or [plain].',
    '',
    '[ref]: https://example.invalid "Title"',
  ].join('\n')
  const { view } = setup(source)
  expect(view.contentDOM.textContent).toBe(
    'StartSee the docs, Ref and ref, but not [nope][missing] or [plain].' +
      '[ref]: https://example.invalid "Title"',
  )
  expect(
    Array.from(view.contentDOM.querySelectorAll('.md-link'), (link) => link.textContent),
  ).toEqual(['the docs', 'Ref', 'ref'])
  expect(view.contentDOM.querySelector('.md-linkdef')?.textContent).toBe(
    '[ref]: https://example.invalid "Title"',
  )
  view.dispatch({ selection: { anchor: source.indexOf('the docs') + 1 } })
  expect(view.contentDOM.textContent).toContain('See [the docs][ref], Ref')
})

test('a reference image uses its local definition', () => {
  const { view } = setup('Start\n\n![sketch][img]\n\n[img]: ./assets/field-sketch.svg')
  expect(view.contentDOM.querySelector('img.md-image')?.getAttribute('src')).toBe(
    './assets/field-sketch.svg',
  )
})

test('angle-bracket links hide their brackets until the caret is inside', () => {
  const source = 'Start\n\nVisit <https://example.invalid> or <me@example.invalid>.'
  const { view } = setup(source)
  expect(view.contentDOM.textContent).toBe(
    'StartVisit https://example.invalid or me@example.invalid.',
  )
  expect(view.contentDOM.querySelectorAll('.md-link')).toHaveLength(2)
  view.dispatch({ selection: { anchor: source.indexOf('example') } })
  expect(view.contentDOM.textContent).toContain('<https://example.invalid>')
})

test('raw HTML shows as faint source without switching off the rest of its line', () => {
  const { view } = setup('Start\n\nA <span>**bold**</span> word <!-- note -->')
  expect(
    Array.from(view.contentDOM.querySelectorAll('.md-html'), (tag) => tag.textContent),
  ).toEqual(['<span>', '</span>', '<!-- note -->'])
  expect(view.contentDOM.querySelector('.md-strong')?.textContent).toBe('bold')
  const block = setup('Start\n\n<div>\n**html**\n</div>')
  expect(block.view.contentDOM.querySelectorAll('.md-html-block')).toHaveLength(3)
  expect(block.view.contentDOM.querySelector('.md-strong')).toBeNull()
})

// Backslash escapes decode first: the note's `\\\\` is `\\` and `\/` is `/`.
test.each([
  '/\\example.invalid/a.png',
  '\\\\\\\\example.invalid/a.png',
  '/\\/example.invalid/a.png',
])('an image path the browser resolves off-origin stays literal: %s', (url) => {
  const source = `Start\n\n![remote](${url})\n\n![ref][img]\n\n[img]: ${url}`
  const { view } = setup(source)
  expect(view.contentDOM.querySelector('img')).toBeNull()
})

test('an angle-bracketed image destination loads its plain path', () => {
  const source =
    'Start\n\n![x](<./assets/field-sketch.svg>)\n\n![y][img]\n\n[img]: <./assets/field-sketch.svg>'
  const { view } = setup(source)
  expect(
    Array.from(view.contentDOM.querySelectorAll('img.md-image'), (img) => img.getAttribute('src')),
  ).toEqual(['./assets/field-sketch.svg', './assets/field-sketch.svg'])
})

test('a wiki link inside the text of a Markdown link wins, in a rendered table cell too', () => {
  const source =
    'Start\n\n[see [[Field guide]]](url)\n\n| a |\n| --- |\n| [see [[Field guide]]](url) |'
  const { view } = setup(source, files)
  expect(
    Array.from(view.contentDOM.querySelectorAll('.md-wiki'), (link) => link.textContent),
  ).toEqual(['Field guide', 'Field guide'])
  expect(view.contentDOM.querySelector('.cm-line .md-link')).toBeNull()
  expect(view.contentDOM.querySelector('table td')?.textContent).toBe('[see Field guide](url)')
})

test('brackets that are not a rendered link keep their inner formatting', () => {
  const { view } = setup('Start\n\nSee [the **key** point] and [*soft*][missing] here')
  expect(view.contentDOM.textContent).toBe('StartSee [the key point] and [soft][missing] here')
  expect(view.contentDOM.querySelector('.md-strong')?.textContent).toBe('key')
  expect(view.contentDOM.querySelector('.md-em')?.textContent).toBe('soft')
})

test('an indented table stays styled source rather than skipping arrow landing', () => {
  const source = 'Start\n\n  | a | b |\n  | --- | --- |\n  | 1 | **two** |\n\nAfter'
  const { view } = setup(source)
  expect(view.contentDOM.querySelector('table.md-table')).toBeNull()
  expect(view.contentDOM.querySelectorAll('.md-table-line')).toHaveLength(3)
})

test('definitions inside leading frontmatter do not resolve references in the body', () => {
  const source =
    '---\n[ref]: ./assets/field-sketch.svg\n[^note]: metadata\n---\n\n![x][ref] and Body[^note]'
  const { view } = setup(source)
  view.dispatch({ selection: { anchor: 0 } })
  expect(view.contentDOM.querySelector('img')).toBeNull()
  expect(view.contentDOM.querySelector('.md-footnote-ref')).toBeNull()
})

test('unlinked brackets keep their inner formatting in a rendered table cell', () => {
  const { view } = setup('Start\n\n| a |\n| --- |\n| [the **key** point] |')
  expect(view.contentDOM.querySelector('table td')?.textContent).toBe('[the key point]')
  expect(view.contentDOM.querySelector('table .md-strong')?.textContent).toBe('key')
})

test.each([
  ['**bold**', 'bold'],
  ['*soft*', 'soft'],
  ['~~gone~~', 'gone'],
  ['`code`', 'code'],
  ['[label](url)', 'label'],
])('a caret touching either edge of %s reveals its markers', (construct, shown) => {
  const source = `Start\n\nA ${construct} word`
  const { view } = setup(source)
  const from = source.indexOf(construct)
  const to = from + construct.length
  for (const anchor of [from, to]) {
    view.dispatch({ selection: { anchor } })
    expect(view.contentDOM.textContent).toBe(`StartA ${construct} word`)
  }
  for (const anchor of [from - 1, to + 1]) {
    view.dispatch({ selection: { anchor } })
    expect(view.contentDOM.textContent).toBe(`StartA ${shown} word`)
  }
})

function hostSetup(source: string, host: MarkdownHost) {
  const editor = createEditor(
    document.body.appendChild(document.createElement('div')),
    source,
    undefined,
    host,
  )
  editors.push(editor)
  return editor
}

test('a resolved embed mounts the live view from the host, and unmounts when the embed is removed', () => {
  const mounted: string[] = []
  const unmounted: string[] = []
  const source = 'Start\n\n![[rows.csv#query]]\n\nEnd'
  const { view } = hostSetup(source, {
    resolveWiki: (target) => ({ status: 'resolved', path: target }),
    mountEmbed: (target, selector, element) => {
      mounted.push(`${target}#${selector}`)
      element.textContent = 'live table'
      return () => unmounted.push(target)
    },
  })
  expect(mounted).toEqual(['rows.csv#query'])
  expect(view.contentDOM.querySelector('.md-embed-live')?.textContent).toBe('live table')
  const element = view.contentDOM.querySelector('.md-embed-live')
  view.dispatch({ selection: { anchor: source.indexOf('rows') } })
  expect(view.contentDOM.textContent).toContain('![[rows.csv#query]]')
  view.dispatch({ selection: { anchor: 0 } })
  expect(view.contentDOM.textContent).not.toContain('![[rows.csv#query]]')
  view.dispatch({ selection: { anchor: source.indexOf('rows') } })
  expect(mounted).toEqual(['rows.csv#query'])
  expect(unmounted).toEqual([])
  expect(view.contentDOM.querySelector('.md-embed-live')).toBe(element)
  expect(view.contentDOM.querySelector('.md-embed-live')?.textContent).toBe('live table')
  const from = source.indexOf('![[')
  view.dispatch({ changes: { from, to: from + '![[rows.csv#query]]'.length } })
  expect(unmounted).toEqual(['rows.csv'])
  expect(view.contentDOM.querySelector('.md-embed-live')).toBeNull()
})

test('an image embed stays an image even when the host mounts live embeds', () => {
  const mounted: string[] = []
  const { view } = hostSetup('Start\n\n![[pic.png]]', {
    resolveWiki: (target) => ({ status: 'resolved', path: target, imageSrc: '/pic.png' }),
    mountEmbed: (target) => {
      mounted.push(target)
      return () => {}
    },
  })
  expect(mounted).toEqual([])
  expect(view.contentDOM.querySelector('img.md-image')).not.toBeNull()
})

test('a pending wiki link renders as a link, then as unresolved after refresh', () => {
  let answer: WikiResolution = { status: 'pending' }
  const editor = hostSetup('Start\n\nSee [[later]] now', { resolveWiki: () => answer })
  const { contentDOM } = editor.view
  expect(contentDOM.querySelector('.md-wiki')?.textContent).toBe('later')
  answer = { status: 'missing' }
  expect(contentDOM.querySelector('.md-wiki-missing')).toBeNull()
  editor.refresh()
  expect(contentDOM.querySelector('.md-wiki-missing')?.textContent).toBe('later')
})

test('a refresh rebuilds a rendered table, whose cells resolve wiki links too', () => {
  let answer: WikiResolution = { status: 'pending' }
  const editor = hostSetup('Start\n\n| a |\n| --- |\n| [[later]] |', {
    resolveWiki: () => answer,
  })
  expect(editor.view.contentDOM.querySelector('table .md-wiki')).not.toBeNull()
  answer = { status: 'missing' }
  editor.refresh()
  expect(editor.view.contentDOM.querySelector('table .md-wiki-missing')).not.toBeNull()
})

test('the host decides which image sources render', () => {
  const source = 'Start\n\n![kept](./a.png)\n\n![dropped](./b.png)'
  const { view } = hostSetup(source, {
    imageSource: (url) => (url === './a.png' ? 'blob:local/a' : null),
  })
  const images = view.contentDOM.querySelectorAll('img.md-image')
  expect(Array.from(images, (image) => image.getAttribute('src'))).toEqual(['blob:local/a'])
  expect(view.contentDOM.textContent).toContain('![dropped](./b.png)')
  expect(view.state.doc.toString()).toBe(source)
})

test('an image the host cannot find shows as an unresolved embed', () => {
  const source = 'Start\n\n![gone](./gone.png)'
  const { view } = hostSetup(source, { imageSource: () => ({ status: 'missing' }) })
  expect(view.contentDOM.querySelector('.md-embed-missing')?.textContent).toBe(
    'Unresolved embed: ./gone.png',
  )
  expect(view.contentDOM.textContent).not.toContain('![gone]')
  view.dispatch({ selection: { anchor: source.length } })
  expect(view.contentDOM.textContent).toContain('![gone](./gone.png)')
  expect(view.contentDOM.querySelector('.md-embed-missing')).not.toBeNull()
  expect(view.state.doc.toString()).toBe(source)
})

test('with no host, images and embeds stay literal or unresolved and links are missing', () => {
  const { view } = hostSetup('Start\n\n![a](./a.png) [[note]]\n\n![[note]]', {})
  expect(view.contentDOM.querySelector('img.md-image')).toBeNull()
  expect(view.contentDOM.querySelector('.md-wiki-missing')?.textContent).toBe('note')
  expect(view.contentDOM.querySelector('.md-embed-missing')?.textContent).toBe(
    'Unresolved embed: note',
  )
})

test('a resolved embed without text shows a card with its path', () => {
  const { view } = hostSetup('Start\n\n![[note]]', {
    resolveWiki: () => ({ status: 'resolved', path: 'notes/note.md' }),
  })
  expect(view.contentDOM.querySelector('.md-embed')?.textContent).toBe(
    'notes/note.md',
  )
})

const mac = /Mac|iPhone|iPad/.test(navigator.platform)
const mod = { metaKey: mac, ctrlKey: !mac }

function press(target: Element, keys: MouseEventInit = {}) {
  target.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0, ...keys }))
}

test.each([
  ['a plain click follows', {}, ['Field guide', 'Habits']],
  ['Mod-click follows', mod, ['Field guide', 'Habits']],
  ['Alt-click edits instead of following', { altKey: true }, undefined],
] as const)('%s a wiki link', (_, keys, opened) => {
  let followed: [string, string | undefined] | undefined
  const { view } = hostSetup('Start\n\nSee [[Field guide#Habits|habits]] now', {
    resolveWiki: () => ({ status: 'resolved', path: 'Field guide.md' }),
    openWiki: (target, fragment) => {
      followed = [target, fragment]
    },
  })
  press(view.contentDOM.querySelector('.md-wiki')!, keys)
  expect(followed).toEqual(opened)
})

test.each([
  ['an inline link', 'See [the paper](raw/paper.pdf?cite=n_1) now', 'raw/paper.pdf?cite=n_1'],
  ['a reference link', 'See [the paper][p] now\n\n[p]: <raw/the paper.pdf>', 'raw/the paper.pdf'],
  ['an autolink', 'See <https://example.com/a> now', 'https://example.com/a'],
  // CommonMark's destination: escapes and entities decoded.
  ['an escaped destination', 'See [the paper](paper\\(final\\).pdf) now', 'paper(final).pdf'],
  [
    'an entity in a destination',
    'See [the query](https://a.com/?a=1&amp;b=2) now',
    'https://a.com/?a=1&b=2',
  ],
  ['an email autolink', 'See <alice@example.com> now', 'mailto:alice@example.com'],
  [
    'an unknown entity',
    'See [the query](https://a.com/?q=&notit;) now',
    'https://a.com/?q=&notit;',
  ],
])('a click on %s hands its URL to the host, and Alt-click does not', (_, source, url) => {
  const followed: string[] = []
  const { view } = hostSetup(`Start\n\n${source}`, {
    canOpenLink: () => true,
    openLink: (href) => followed.push(href),
  })
  const link = view.contentDOM.querySelector('.md-link')!
  press(link, { altKey: true })
  expect(followed).toEqual([])
  press(link)
  expect(followed).toEqual([url])
})

test('only links the host can open are followable', () => {
  const followed: string[] = []
  const { view } = hostSetup(
    'Start\n\n[cite](a.pdf?cite=n_1) [web](https://example.com) [[Field guide]] [[gone]] [[#Top]]',
    {
      canOpenLink: (url) => url.includes('?cite='),
      openLink: (url) => followed.push(url),
      resolveWiki: (target) =>
        target === 'gone' ? { status: 'missing' } : { status: 'resolved', path: `${target}.md` },
      openWiki: () => {},
    },
  )
  const followable = Array.from(
    view.contentDOM.querySelectorAll('.md-follow'),
    (e) => e.textContent,
  )
  expect(followable).toEqual(['cite', 'Field guide'])
  const web = Array.from(view.contentDOM.querySelectorAll('.md-link')).find(
    (e) => e.textContent === 'web',
  )!
  press(web)
  expect(followed).toEqual([])
})

test.each([
  [
    'an inline link',
    '[asd](http://www.asd.com "Home")',
    ['[', ']', '(', ')'],
    'http://www.asd.com',
  ],
  ['a reference link', '[asd][home]\n\n[home]: http://www.asd.com', ['[', ']', '[home]'], null],
])(
  'once revealed, %s shows its destination as a link and dims its brackets',
  (_, link, marks, url) => {
    const source = `Start\n\n${link}`
    const { view } = hostSetup(source, {})
    view.dispatch({ selection: { anchor: source.indexOf('asd') + 1 } })
    const texts = (selector: string) =>
      Array.from(view.contentDOM.querySelectorAll(selector), (e) => e.textContent)
    expect(texts('.md-link-mark')).toEqual(marks)
    expect(texts('.md-link-url')).toEqual(url ? [url] : [])
    expect(texts('.md-link')).toEqual(['asd'])
  },
)

test('a click on a same-note heading link moves the caret to that heading', () => {
  const source = 'Start\n\nSee [[#Next steps|the plan]] below\n\n## Next steps\n\nBody'
  const { view } = hostSetup(source, {})
  const link = view.contentDOM.querySelector('.md-follow')!
  expect(link.textContent).toBe('the plan')
  press(link)
  expect(view.state.selection.main.head).toBe(source.indexOf('## Next steps'))
})

test('a heading link matches the text of a heading that has links', () => {
  // The text of a Markdown link counts, and that of a wiki link doesn't.
  const source =
    'Start\n\n[[#Linked heading]] [[#See]] [[#See the plan]]\n\n## Linked [heading](https://example.com)\n\n## See [[plan|the plan]]'
  const { view } = hostSetup(source, {})
  const links = Array.from(view.contentDOM.querySelectorAll('.md-follow'))
  expect(links.map((e) => e.textContent)).toEqual(['Linked heading', 'See'])
  press(links[0])
  expect(view.state.selection.main.head).toBe(source.indexOf('## Linked'))
  press(links[1])
  expect(view.state.selection.main.head).toBe(source.indexOf('## See'))
})

test('a heading link finds headings in quotes and with entities', () => {
  const source = 'Start\n\n[[#Nested]] [[#Me & You]]\n\n> ## Nested\n\n## Me &amp; You'
  const { view } = hostSetup(source, {})
  const links = Array.from(view.contentDOM.querySelectorAll('.md-follow'))
  expect(links.map((e) => e.textContent)).toEqual(['Nested', 'Me & You'])
  press(links[0])
  expect(view.state.selection.main.head).toBe(source.indexOf('## Nested'))
  press(links[1])
  expect(view.state.selection.main.head).toBe(source.indexOf('## Me'))
})

test('a heading link with no matching heading is not followable', () => {
  const { view } = hostSetup('Start\n\nSee [[#Nowhere]]\n\n## Next steps', {})
  expect(view.contentDOM.querySelector('.md-follow')).toBeNull()
})

test('only a followable web link is marked external', () => {
  const { view } = hostSetup(
    'Start\n\n[web](https://example.com) [cite](a.pdf?cite=n_1) [mail](mailto:a@b.c)',
    { canOpenLink: () => true, openLink: () => {} },
  )
  expect(
    Array.from(view.contentDOM.querySelectorAll('.md-link-external'), (e) => e.textContent),
  ).toEqual(['web'])
})

test('a click on a link in a table edits its cell, and one with a key follows it', () => {
  const followed: string[] = []
  const source =
    'Start\n\n| Source | Note |\n| --- | --- |\n| [paper](a.pdf?cite=n_1) | [[Field guide]] |'
  const { view } = hostSetup(source, {
    canOpenLink: () => true,
    openLink: (url) => followed.push(url),
    resolveWiki: (target) => ({ status: 'resolved', path: `${target}.md` }),
    openWiki: (target) => followed.push(`wiki:${target}`),
  })
  const links = Array.from(view.contentDOM.querySelectorAll('.md-table .md-follow'))
  expect(links.map((e) => e.textContent)).toEqual(['paper', 'Field guide'])
  links.forEach((link) => press(link, { ctrlKey: true }))
  expect(followed).toEqual(['a.pdf?cite=n_1', 'wiki:Field guide'])
  expect(view.contentDOM.querySelector('textarea')).toBeNull()
  press(links[0])
  expect(followed).toHaveLength(2)
  expect(view.contentDOM.querySelector('textarea')?.value).toBe('[paper](a.pdf?cite=n_1)')
})

test('a link revealed by the caret is edited, not followed', () => {
  const source = 'Start\n\n[cite](a.pdf?cite=n_1) and [[Field guide]]'
  const { view } = hostSetup(source, {
    canOpenLink: () => true,
    openLink: () => {},
    resolveWiki: (target) => ({ status: 'resolved', path: `${target}.md` }),
    openWiki: () => {},
  })
  const followable = () =>
    Array.from(view.contentDOM.querySelectorAll('.md-follow'), (e) => e.textContent)
  view.dispatch({ selection: { anchor: source.indexOf('cite') + 1 } })
  expect(followable()).toEqual(['Field guide'])
  view.dispatch({ selection: { anchor: source.indexOf('Field') + 1 } })
  expect(followable()).toEqual(['cite'])
})

test('holding Alt marks the editor, so followable links show the text cursor', () => {
  const { view } = hostSetup('Start', {})
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Alt', altKey: true }))
  expect(view.dom.hasAttribute('data-alt')).toBe(true)
  window.dispatchEvent(new KeyboardEvent('keyup', { key: 'Alt' }))
  expect(view.dom.hasAttribute('data-alt')).toBe(false)
  view.contentDOM.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, altKey: true }))
  expect(view.dom.hasAttribute('data-alt')).toBe(true)
  window.dispatchEvent(new Event('blur'))
  expect(view.dom.hasAttribute('data-alt')).toBe(false)
})

test('starting a nested item does not make a heading of the item above', () => {
  const source = '- a\n  - '
  const { view } = setup(source)
  view.dispatch({ selection: { anchor: source.length } })
  expect(view.contentDOM.querySelector('.md-h2')).toBeNull()
  view.dispatch(view.state.replaceSelection('b'))
  expect(view.contentDOM.querySelectorAll('.md-list-marker')).toHaveLength(2)
})

test.each([
  ['below a code block', '```js\ncode\n```\n|after\n\n# T', deleteCharBackward, '```'],
  ['above a code block', 'before|\n```js\ncode\n```', deleteCharForward, '```js'],
  ['below an underlined heading', 'T\n===\n|after', deleteCharBackward, '==='],
  ['with another caret', 'a\n\n```js\ncode\n```\n|after', deleteCharBackward, '```'],
])('a deletion %s shows its hidden line first', (name, source, run, line) => {
  const at = source.indexOf('|')
  const doc = source.replace('|', '')
  const { view } = createEditor(document.body, doc)
  onTestFinished(() => view.destroy())
  const { cursor, create } = EditorSelection
  const carets = name.includes('another') ? [cursor(1), cursor(at)] : [cursor(at)]
  view.dispatch({ selection: create(carets), userEvent: 'select' })
  expect(view.contentDOM.textContent).not.toContain(line)
  run(view)
  expect(view.state.doc.toString()).toBe(doc)
  const { main, ranges } = view.state.selection
  expect([ranges.length, view.state.doc.lineAt(main.head).text]).toEqual([1, line])
  expect(view.contentDOM.textContent).toContain(line)
})

test('a deletion removes an empty line beside a code block', () => {
  const { view } = createEditor(document.body, '```js\ncode\n```\n\nafter')
  onTestFinished(() => view.destroy())
  view.dispatch({ selection: { anchor: 15 }, userEvent: 'select' })
  deleteCharBackward(view)
  expect(view.state.doc.toString()).toBe('```js\ncode\n```\nafter')
})

test('undo in a table that is not drawn shows the marks at the caret', () => {
  const doc = '| a |\n| - |\n| **bold** |\n\nafter'
  const { view, setTableMode } = createEditor(document.body, doc)
  onTestFinished(() => view.destroy())
  setTableMode('source')
  const at = doc.indexOf('** |') + 2
  view.dispatch({ selection: { anchor: at }, userEvent: 'select' })
  view.dispatch({ changes: { from: at, insert: '!' }, userEvent: 'input.type' })
  view.dispatch({ selection: { anchor: view.state.doc.length }, userEvent: 'select' })
  undo(view)
  expect(view.contentDOM.textContent).toContain('**bold**')
})

test('a task keeps its box when the application refuses the change', () => {
  const { view } = createEditor(document.body, 'a\n\n- [ ] b')
  onTestFinished(() => view.destroy())
  view.dispatch({
    effects: StateEffect.appendConfig.of(EditorState.changeFilter.of(() => false)),
  })
  const box = view.dom.querySelector<HTMLInputElement>('.md-task-checkbox')!
  box.click()
  expect(box.checked).toBe(false)
  expect(view.state.doc.toString()).toBe('a\n\n- [ ] b')
})
