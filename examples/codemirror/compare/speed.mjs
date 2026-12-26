// Times typing in notes of about 100,000 units, in Textify and in Lezer.
//   node compare/speed.mjs [other editor.wasm]
import {TreeFragment} from '@lezer/common'
import {readFileSync} from 'node:fs'
import {openEditor} from '@mempipe/textify'
import {cases, steps} from './notes.mjs'
import {parser} from './parser.mjs'

const wasm = process.argv[2] ?? new URL(import.meta.resolve('@mempipe/textify/editor.wasm'))
const module = new WebAssembly.Module(readFileSync(wasm))
const median = a => a.toSorted((x, y) => x - y)[a.length >> 1]
const worst = a => a.toSorted((x, y) => x - y)[Math.floor(a.length * 0.95)]
const flat = s => Buffer.from(s, 'utf16le').toString('utf16le')
const screen = 4000
const rows = []
for (const [name, {text: start, at, keys, toggle}] of Object.entries(cases)) {
  const edits = steps({at, keys, toggle})
  const session = openEditor(module, start, 'markdown')
  let text = start, tree = parser.parse(text), fragments = TreeFragment.addTree(tree)
  const t = {apply: [], read: [], parse: [], iterate: []}
  const seen = [Math.max(0, (at ?? 0) - screen / 2), 0]
  seen[1] = Math.min(seen[0] + screen, text.length - 200)
  let sum = 0
  const clock = (list, f) => {
    const from = performance.now()
    const result = f()
    list.push(performance.now() - from)
    return result
  }
  for (const edit of edits) {
    text = flat(text.slice(0, edit.from) + edit.insert + text.slice(edit.to))
    clock(t.apply, () => session.apply([edit]))
    sum += clock(t.read, () => session.tree(...seen)).to
    tree = clock(t.parse, () => {
      const change = {fromA: edit.from, toA: edit.to, fromB: edit.from, toB: edit.from + edit.insert.length}
      const next = parser.parse(text, TreeFragment.applyChanges(fragments, [change]))
      fragments = TreeFragment.addTree(next, fragments)
      return next
    })
    clock(t.iterate, () => tree.iterate({from: seen[0], to: seen[1], enter(n) { sum += n.to }}))
  }
  const open = [], parse = []
  for (let i = 0; i < 30; i++) {
    clock(open, () => openEditor(module, start, 'markdown'))
    clock(parse, () => parser.parse(start))
  }
  const cell = list => list.length ? `${median(list.slice(40)).toFixed(3)} (${worst(list.slice(40)).toFixed(3)})` : '-'
  rows.push({name, units: start.length, 'Textify edit': cell(t.apply), 'Textify screen': cell(t.read),
             'Lezer edit': cell(t.parse), 'Lezer screen': cell(t.iterate),
             'Textify open': median(open.slice(5)).toFixed(2), 'Lezer open': median(parse.slice(5)).toFixed(2)})
}
console.table(rows)
