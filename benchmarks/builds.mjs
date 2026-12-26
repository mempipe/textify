// Times the same work in two builds of the editor module, taking turns, and checks
// that both read Mermaid and JSON alike.
//   node benchmarks/builds.mjs <other editor.wasm>
// Whichever build comes second opens large JSON a few percent slower, even when
// both are the same.
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {openEditor} from '../packages/textify-wasm/src/editor.mjs'
import {fixture} from './fixtures.mjs'

const current = new URL('../packages/textify-wasm/dist/editor.wasm', import.meta.url)
const builds = [process.argv[2], current].map(path => new WebAssembly.Module(readFileSync(path)))
const yaml = `---\n${Array.from({length: 4000}, (_, i) => `key${i}: [a, "text ${i}", {b: c}]\n`).join('')}---\nText\n`
const cases = {
  ...Object.fromEntries(['Mermaid', 'Gantt 1,000', 'JSON pretty', 'JSON minified', 'Markdown'].map(name => [name, fixture(name)])),
  'YAML frontmatter': {src: yaml, language: 'markdown', middle: yaml.indexOf('text 2000')},
}
const ms = f => {
  const from = performance.now()
  f()
  return performance.now() - from
}
const median = list => list.toSorted((a, b) => a - b)[list.length >> 1]
const rows = []
for (const [name, {src, language, middle}] of Object.entries(cases)) {
  const open = [[], []], edit = [[], []]
  for (let round = 0; round < 30; round++) {
    for (const i of round % 2 ? [1, 0] : [0, 1]) {
      let session
      open[i].push(ms(() => { session = openEditor(builds[i], src, language) }))
      const typed = () => {
        for (let j = 0; j < 100; j++) {
          session.apply([{from: middle, to: middle, insert: 'x'}])
          session.apply([{from: middle, to: middle + 1, insert: ''}])
        }
      }
      typed()
      edit[i].push(ms(typed) / 200)
    }
  }
  const [a, b] = builds.map(build => openEditor(build, src, language))
  if (language !== 'markdown') {
    let seed = 1
    const random = n => (seed = Math.imul(seed, 48271) >>> 0) % n
    for (let j = 0; j < 60; j++) {
      const from = random(a.length - 20), change = [{from, to: from + random(9), insert: ['', 'x', '\n', '"', '  ', ']'][random(6)]}]
      a.apply(change)
      b.apply(change)
    }
    assert.deepEqual(a.tokens(), b.tokens())
    assert.deepEqual(a.diagnostics(), b.diagnostics())
  }
  const cell = ([x, y], digits) => `${median(x).toFixed(digits)} → ${median(y).toFixed(digits)} (${((median(y) / median(x) - 1) * 100).toFixed(1)}%)`
  rows.push({name, units: src.length, 'open, ms': cell(open, 2), 'one key, ms': cell(edit, 4)})
}
console.table(rows)
