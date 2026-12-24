import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import test from 'node:test'
import {EditorState} from '@codemirror/state'
import {openEditor} from '@mempipe/textify'
import {decorate, follow} from './textify.mjs'

const wasm = new URL(import.meta.resolve('@mempipe/textify/editor.wasm'))
const module = new WebAssembly.Module(readFileSync(wasm))

function marks(session, from = 0, to = session.length) {
  const found = []
  decorate(session, [{from, to}]).between(0, session.length, (start, end, {spec}) => {
    found.push([start, end, spec.class ?? spec.widget.kind])
  })
  return found
}

test('highlights a range and marks its errors', () => {
  const session = openEditor(module, 'gantt\n  Plan :a1, 2026-12-01,\n  weekday funday\n', 'mermaid')
  assert.deepEqual(marks(session, 6, 31), [
    [8, 12, 'tx-label'], [14, 16, 'tx-name'], [18, 28, 'tx-value'], [29, 29, 'MissingEnd'],
  ])
  assert.deepEqual(marks(session, 32, 46).at(-1), [40, 46, 'tx-error'])
})

test('highlights JSON and marks its errors', () => {
  const session = openEditor(module, '{"id": 1, "list": ["a", null, true, false] "ok": tru}', 'json')
  assert.deepEqual(marks(session), [
    [1, 5, 'tx-keyword'], [7, 8, 'tx-value'], [10, 16, 'tx-keyword'], [19, 22, 'tx-label'],
    [24, 28, 'tx-name'], [30, 34, 'tx-name'], [36, 41, 'tx-name'],
    [43, 43, 'MissingComma'], [43, 47, 'tx-keyword'], [49, 52, 'tx-error'],
  ])
})

test('the session follows every transaction', () => {
  // A CRLF file, which CodeMirror stores with one unit for each line break.
  let state = EditorState.create({doc: 'mindmap\r\n  root\r\n    a[Docs]\r\n    b\r\n'})
  const session = openEditor(module, state.doc.toString(), 'mermaid')
  for (const changes of [
    [{from: 26, to: 27}, {from: 10, to: 14, insert: 'Top 🚀'}],
    [{from: 0, insert: '%% note\r\n'}, {from: 0, insert: '%% more\n'}],
    [{from: 20, to: 30, insert: ''}],
    {from: 0, to: 5},
  ]) {
    const transaction = state.update({changes})
    follow(session, transaction.changes)
    state = transaction.state
    const text = state.doc.toString()
    assert.equal(session.slice(), text)
    assert.deepEqual(marks(session), marks(openEditor(module, text, 'mermaid')))
  }
})
