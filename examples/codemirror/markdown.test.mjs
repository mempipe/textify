import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import test from 'node:test'
import {history, redo, undo} from '@codemirror/commands'
import {EditorState} from '@codemirror/state'
import {openEditor} from '@mempipe/textify'
import {decorate, markdown} from './markdown.mjs'

const wasm = new URL(import.meta.resolve('@mempipe/textify/editor.wasm'))
const module = new WebAssembly.Module(readFileSync(wasm))
const open = doc => {
  const extension = markdown(module)
  return [EditorState.create({doc, extensions: [history(), extension]}), extension.syntax]
}
const fresh = state => openEditor(module, state.doc.toString(), 'markdown').tree()

test('highlights quotes, lists and what is inside a paragraph', () => {
  const [state, syntax] = open('> - a **b\n>   c**\n')
  const found = []
  decorate(state.field(syntax), state.doc, [{from: 0, to: state.doc.length}])
    .between(0, state.doc.length, (from, to, {spec}) => { found.push([from, to, spec.class]) })
  assert.deepEqual(found, [
    [0, 0, 'md-quote'], [0, 1, 'md-mark'], [2, 3, 'md-mark'], [6, 17, 'md-strong'], [6, 8, 'md-mark'],
    [10, 10, 'md-quote'], [10, 11, 'md-mark'], [15, 17, 'md-mark'],
  ])
})
test('highlights a wiki link and its marks', () => {
  const [state, syntax] = open('[[a|b]]')
  const found = []
  decorate(state.field(syntax), state.doc, [{from: 0, to: state.doc.length}])
    .between(0, state.doc.length, (from, to, {spec}) => { found.push([from, to, spec.class]) })
  assert.deepEqual(found, [
    [0, 7, 'md-link'], [0, 2, 'md-mark'], [3, 4, 'md-mark'], [5, 7, 'md-mark'],
  ])
})
test('highlights a footnote, its references and their marks', () => {
  const [state, syntax] = open('a[^1]\n\n[^1]: b\n')
  const found = []
  decorate(state.field(syntax), state.doc, [{from: 0, to: state.doc.length}])
    .between(0, state.doc.length, (from, to, {spec}) => { found.push([from, to, spec.class]) })
  assert.deepEqual(found.sort((a, b) => a[0] - b[0]), [
    [1, 5, 'md-link'], [1, 3, 'md-mark'], [3, 4, 'md-label'], [4, 5, 'md-mark'],
    [7, 9, 'md-mark'], [9, 10, 'md-label'], [10, 12, 'md-mark'],
  ])
})
test('highlights a hashtag and its marks', () => {
  const [state, syntax] = open('#a/b(1)')
  const found = []
  decorate(state.field(syntax), state.doc, [{from: 0, to: state.doc.length}])
    .between(0, state.doc.length, (from, to, {spec}) => { found.push([from, to, spec.class]) })
  assert.deepEqual(found, [
    [0, 7, 'md-label'], [0, 1, 'md-mark'], [2, 3, 'md-mark'], [4, 5, 'md-mark'], [6, 7, 'md-mark'],
  ])
})
test('a block above the visible text is not highlighted', () => {
  const [state, syntax] = open('# a\nb\n')
  assert.equal(decorate(state.field(syntax), state.doc, [{from: 4, to: 6}]).size, 0)
})
test('undo, redo and a state that is never shown', () => {
  let [state, syntax] = open('> a\n> b\n\n| a |\n| - |\n')
  const start = state
  const check = s => assert.deepEqual(s.field(syntax).tree(), fresh(s))
  const run = command => command({state, dispatch: tr => { state = tr.state }})
  for (const changes of [{from: 0, to: 2}, [{from: 0, insert: '- '}, {from: 6, insert: '**x**'}], {from: 9, insert: '\n\n'}]) {
    // CodeMirror can work out a state and drop it.
    check(state.update({changes: {from: 0, insert: '# '}}).state)
    state = state.update({changes, userEvent: 'input', annotations: []}).state
    check(state)
  }
  const end = state
  while (run(undo)) check(state)
  assert.equal(state.doc.toString(), start.doc.toString())
  while (run(redo)) check(state)
  assert.equal(state.doc.toString(), end.doc.toString())
  check(start)
})
