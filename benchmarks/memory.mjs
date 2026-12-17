// Prints how much one open document adds to this process, after garbage
// collection: JavaScript heap, resident memory and Wasm memory capacity.
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {pathToFileURL} from 'node:url'
import {fixture} from './fixtures.mjs'

const [name, script, path, storage] = process.argv.slice(2)

// The editor doesn't expose its instance, so note its memory on the way in.
let memory
WebAssembly.Instance = class extends WebAssembly.Instance {
  constructor(...args) {
    super(...args)
    memory = this.exports.memory
  }
}
const {openEditor} = await import(pathToFileURL(script))
const {src, language, edits, expected} = fixture(name)
const module = new WebAssembly.Module(readFileSync(path))

function usage() {
  gc()
  const {heapUsed, rss} = process.memoryUsage()
  return {heapUsed, rss}
}
const before = usage()
const doc = openEditor(module, src, language, {storage})
const since = () => {
  const now = usage()
  return [now.heapUsed - before.heapUsed, now.rss - before.rss, memory.buffer.byteLength]
}
const open = since()
for (const at of edits) doc.apply([{from: at, to: at + 1, insert: 'X'}])
const edited = since()
assert.equal(doc.slice(), expected)
console.log(JSON.stringify([...open, ...edited]))
