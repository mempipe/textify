// Shows how much WebAssembly memory older versions take, when each is dropped
// after the next edit and when all are kept.
//   node compare/memory.mjs
import {readFileSync} from 'node:fs'
import {cases, steps} from './notes.mjs'

let memory
WebAssembly.Instance = class extends WebAssembly.Instance {
  constructor(...args) {
    super(...args)
    memory = this.exports.memory
  }
}
const {openVersions} = await import('@mempipe/textify')
const wasm = new URL(import.meta.resolve('@mempipe/textify/editor.wasm'))
const module = new WebAssembly.Module(readFileSync(wasm))
const size = () => memory.buffer.byteLength / 2 ** 20
const rows = []
for (const [name, plan] of Object.entries(cases)) {
  const row = {name}
  for (const keep of [false, true]) {
    let version = openVersions(module, plan.text, 'markdown')
    const open = size(), kept = [], edits = steps(plan, 4000)
    for (const [i, edit] of edits.entries()) {
      version = version.apply([edit])
      if (keep) kept.push(version)
      // Dropped versions are only freed between turns.
      if (i % 10 === 0) await new Promise(done => setTimeout(done))
    }
    row['open, MiB'] = open.toFixed(1)
    row[keep ? 'all kept, MiB' : 'dropped, MiB'] = size().toFixed(1)
  }
  rows.push(row)
}
console.table(rows)
