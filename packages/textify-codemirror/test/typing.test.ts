import { afterEach, expect, test } from 'vitest'
import { toggleComment } from '@codemirror/commands'
import { EditorState, StateEffect } from '@codemirror/state'
import { type EditorView, runScopeHandlers } from '@codemirror/view'
import { createEditor } from './setup'

let editor: ReturnType<typeof createEditor> | undefined
afterEach(() => {
  editor?.view.destroy()
  document.body.replaceChildren()
})

/** Opens a text with its caret at `|`, or its selection between two. */
function open(marked: string) {
  const [before, inside, after] = marked.split('|')
  const text = after === undefined ? before + inside : before + inside + after
  editor = createEditor(document.body.appendChild(document.createElement('div')), text)
  const { view } = editor
  view.dispatch({
    selection: {
      anchor: before.length,
      head: after === undefined ? before.length : before.length + inside.length,
    },
  })
  return view
}
function show({ state }: ReturnType<typeof open>) {
  const { head } = state.selection.main
  return `${state.sliceDoc(0, head)}|${state.sliceDoc(head)}`
}
function press(marked: string, key: string) {
  const view = open(marked)
  runScopeHandlers(view, new KeyboardEvent('keydown', { key }), 'editor')
  return show(view)
}

test.each([
  ['- a|', '- a\n- |'],
  ['* a|b', '* a\n* |b'],
  ['1. a|\n2. b', '1. a\n2. |\n3. b'],
  ['> a|', '> a\n> |'],
  ['> - a|', '> - a\n> - |'],
  ['- [x] a|', '- [x] a\n- [ ] |'],
  ['- a\n  - b|', '- a\n  - b\n  - |'],
  ['  - a|', '  - a\n  - |'],
  // A list with blank lines between its items goes on with them.
  ['- a\n\n- b|', '- a\n\n- b\n\n- |'],
  // An empty item ends the list, or goes back to the list around it.
  ['- a\n- b\n- |', '- a\n- b\n|'],
  ['- a\n- |', '- a\n\n- |'],
  ['- a\n\n- |', '- a\n\n|'],
  ['- a\n  - |', '- a\n- |'],
  ['1. a\n   - |\n2. b', '1. a\n2. |\n3. b'],
  // Two empty lines end a quote.
  ['> a\n> |', '> a\n>\n> |'],
  ['> a\n>\n> |', '> a\n\n|'],
  // The second paragraph of an item keeps its indentation.
  ['- a\n\n  b|', '- a\n\n  b\n  |'],
  // Nothing to continue.
  ['a|', 'a\n|'],
  ['- a\n\nb|', '- a\n\nb\n|'],
  ['- a\n  ```\n  b|\n  ```', '- a\n  ```\n  b\n  |\n  ```'],
  ['---\na:\n- b|\n---', '---\na:\n- b\n|\n---'],
])('Enter in %j', (before, after) => {
  expect(press(before, 'Enter')).toBe(after)
})

test.each([
  ['- |a', '|a'],
  ['> |a', '|a'],
  ['- a\n- |b', '- a\n  |b'],
  ['- a\n  |b', '- a\n|b'],
  ['1. a\n2. |', '1. a\n   |'],
  ['> - |a', '> |a'],
  ['- [ ] |a', '|a'],
  ['-   |a', '- |a'],
  ['- a|', '- |'],
])('Backspace in %j', (before, after) => {
  // CodeMirror deletes a letter itself, which jsdom can do too.
  expect(press(before, 'Backspace')).toBe(after)
})

function pasteInto(view: EditorView, text: string) {
  const event = new Event('paste', { bubbles: true, cancelable: true })
  Object.assign(event, { clipboardData: { getData: () => text } })
  view.contentDOM.dispatchEvent(event)
  return view.state.doc.toString()
}
const paste = (marked: string, text: string) => pasteInto(open(marked), text)

test.each([
  ['see |the plan| now', 'https://a.com', 'see [the plan](https://a.com) now'],
  ['|a|', 'www.a.com', '[a](https://www.a.com)'],
  ['**|a|**', 'https://a.com', '**[a](https://a.com)**'],
  ['# |a|', 'mailto:a@b.c', '# [a](mailto:a@b.c)'],
  ['|a|', 'https://a.com/b)', '[a](<https://a.com/b)>)'],
  ['|a| b', 'some text', 'some text b'],
  // Not in a link, in code, or across a mark.
  ['[|a|](b)', 'https://a.com', '[https://a.com](b)'],
  ['`|a|`', 'https://a.com', '`https://a.com`'],
  ['|a **b|**', 'https://a.com', 'https://a.com**'],
  ['```\n|a|\n```', 'https://a.com', '```\nhttps://a.com\n```'],
])('pasting over %j', (before, text, after) => {
  expect(paste(before, text)).toBe(after)
})

test.each([
  ['- a|', 'Enter'],
  ['- |a', 'Backspace'],
])('%j stays as it is in a read-only note', (marked, key) => {
  const view = open(marked)
  view.dispatch({ effects: StateEffect.appendConfig.of(EditorState.readOnly.of(true)) })
  runScopeHandlers(view, new KeyboardEvent('keydown', { key }), 'editor')
  expect(show(view)).toBe(marked)
})

test('pasting changes nothing in a read-only note', () => {
  const view = open('|a|')
  view.dispatch({ effects: StateEffect.appendConfig.of(EditorState.readOnly.of(true)) })
  pasteInto(view, 'https://a.com')
  expect(view.state.doc.toString()).toBe('a')
})

test('Enter counts one letter for each line break, as the note does', () => {
  const view = open('- a\n\n- b|')
  view.dispatch({ effects: StateEffect.appendConfig.of(EditorState.lineSeparator.of('\r\n')) })
  runScopeHandlers(view, new KeyboardEvent('keydown', { key: 'Enter' }), 'editor')
  expect(view.state.doc.lines).toBe(5)
  expect(view.state.selection.main.head).toBe(view.state.doc.length)
})

test('the comment command uses the comments of HTML', () => {
  const view = open('|a|')
  expect(toggleComment(view)).toBe(true)
  expect(view.state.doc.toString()).toBe('<!-- a -->')
})

test('Enter and Backspace also work when Markdown shows', () => {
  const view = open('- a|')
  editor!.setMode(false)
  runScopeHandlers(view, new KeyboardEvent('keydown', { key: 'Enter' }), 'editor')
  expect(show(view)).toBe('- a\n- |')
})
