// Measures the editor natively and in Wasm. README.md lists the options.
import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {existsSync, mkdirSync, readFileSync, statSync, writeFileSync} from 'node:fs'
import {cpus, release, totalmem, type} from 'node:os'
import {dirname, join, resolve} from 'node:path'
import {fileURLToPath, pathToFileURL} from 'node:url'
import {parseArgs} from 'node:util'
import {buildEditor, buildEngine, root, work} from './build.mjs'
import {fixture, gantts, languages, names} from './fixtures.mjs'
import {openReference, sourceSum} from './reference.mjs'
import {report} from './report.mjs'

const {values: options} = parseArgs({options: {
  reference: {type: 'string'},
  against: {type: 'string'},
  fixture: {type: 'string', multiple: true},
  rounds: {type: 'string', default: '3'},
  'heap-only': {type: 'boolean', default: false},
  out: {type: 'string'},
}})
const rounds = Number(options.rounds)
assert(Number.isInteger(rounds) && rounds > 0, '--rounds takes a positive number')
const against = options.against ?? (options.reference ? '0.4' : undefined)
assert([undefined, '0.4', 'prototype'].includes(against), '--against takes 0.4 or prototype')
assert(!against || options.reference, '--against needs --reference')
// The older engines have no Gantt grammar.
const known = against ? names : [...names, ...gantts]
options.fixture ??= known
for (const name of options.fixture) assert(known.includes(name), `Unknown fixture ${name}. Use one of: ${known.join(', ')}`)

const modules = join(root, 'packages/textify-wasm/dist')
const publicModules = ['editor', 'syntax', 'lines', 'json'].map(name => [name, join(modules, `${name}.wasm`)])
for (const [, path] of publicModules) assert(existsSync(path), 'Build the Wasm modules first: moon run textify-wasm:build')

mkdirSync(work, {recursive: true})

// A variant is one engine in one storage mode. `mode` is the offset that
// crates/tooling/textify-bench/src/lib.rs expects. The current engine comes last.
const engine = {session: join(root, 'crates/adapters/textify-session'), editor: join(root, 'crates/engine/textify-editor')}
const current = {
  label: 'Current', mode: 4, storage: 'shared',
  script: join(root, 'packages/textify-wasm/src/editor.mjs'), module: join(modules, 'editor.wasm'),
}
let variants
if (!against) {
  variants = [{...current, build: buildEngine('current', engine)}]
} else {
  const reference = openReference(options.reference, work)
  if (against === 'prototype') {
    const crates = join(reference, 'crates')
    variants = [{
      label: '0.5 prototype', mode: 4, storage: 'shared',
      build: buildEngine('prototype', {session: join(crates, 'session'), editor: join(crates, 'editor')}),
      script: join(reference, 'web/editor.mjs'), module: buildEditor('prototype', join(reference, 'Cargo.toml')),
    }, {...current, build: buildEngine('current', engine)}]
  } else {
    // One binary holds all three, as in the original comparison.
    const v04 = join(reference, 'bench/v04')
    const build = buildEngine('history', {...engine, v04})
    const old = {build, script: join(v04, 'editor.mjs'), module: buildEditor('v04', join(v04, 'Cargo.toml'))}
    variants = [
      {...old, label: '0.4 rope', mode: 8, storage: 'owned'},
      {...old, label: '0.4 shared', mode: 0, storage: 'shared'},
      {...current, build},
    ]
  }
}
const compiled = new Map()
function load(path) {
  if (!compiled.has(path)) compiled.set(path, new WebAssembly.Module(readFileSync(path)))
  return compiled.get(path)
}
for (const variant of variants) variant.open = (await import(pathToFileURL(variant.script))).openEditor

function native({src, middle, edits}, mode, path) {
  const input = Buffer.concat([
    Buffer.from(new Uint16Array([mode]).buffer),
    Buffer.from(new Uint32Array([middle, ...edits]).buffer),
    Buffer.from(src, 'utf16le'),
  ])
  return JSON.parse(execFileSync(path, [], {input, encoding: 'utf8', maxBuffer: 2 ** 26}))
}

function time(warm, count, fn) {
  const samples = []
  for (let j = 0; j < count + warm; j++) {
    const start = process.hrtime.bigint()
    fn(j)
    const ns = Number(process.hrtime.bigint() - start)
    if (j >= warm) samples.push(ns)
  }
  return samples
}

// The same steps, in the same order, as crates/tooling/textify-bench/src/main.rs.
function web({src, middle, edits, expected}, mode, path, heap) {
  const w = new WebAssembly.Instance(load(path)).exports
  const len = src.length
  function put(text) {
    const pointer = w.buf(text.length)
    const units = new Uint16Array(w.memory.buffer, pointer, text.length)
    for (let i = 0; i < units.length; i++) units[i] = text.charCodeAt(i)
  }
  const single = j => { put(j % 2 ? '' : 'X'); w.step_doc(middle, middle + j % 2) }
  const spread = j => { put('X'); w.step_doc(edits[j], edits[j] + 1) }
  put(src)
  if (heap) {
    const base = w.heap(0)
    w.init(mode)
    const open = w.heap(1) - base, openPeak = w.heap(2) - base
    w.heap(0)
    for (let i = 0; i < len; i += 4096) w.read_doc(i, Math.min(len - i, 4096))
    const read = w.heap(1) - base, readPeak = w.heap(2) - base
    for (let j = 0; j < 1000; j++) single(j)
    const typed = w.heap(1) - base
    for (let j = 0; j < 512; j++) spread(j)
    const changed = w.heap(1) - base
    put(expected)
    w.check_doc()
    return [open, openPeak, read, readPeak, typed, changed]
  }
  w.init(mode)
  const large = len > 5000000
  const samples = [
    time(large ? 3 : 5, large ? 8 : 16, () => { put(src); w.init(mode) }),
    time(0, Math.floor(len / 4096), j => w.read_doc(j * 4096, 4096)),
    time(120, 500, () => w.read_doc(middle, Math.min(4096, len - middle))),
    time(120, 500, j => w.read_doc((j * 512) % (len - 4096), 4096)),
    time(120, 500, j => w.read_doc((j * 91939) % (len - 4096), 4096)),
    time(120, 500, j => w.read_doc((j * 128) % (len - 128), 128)),
    time(500, 1500, single),
  ]
  put(src)
  w.check_doc()
  samples.push(
    time(0, 512, spread),
    time(100, 500, j => w.read_doc((j * 512) % (len - 4096), 4096)),
  )
  put(expected)
  w.check_doc()
  return samples
}

// The public editor, including the copy out of Wasm and the string decoding.
function slices({src, language}, variant) {
  const doc = variant.open(load(variant.module), src, language, {storage: variant.storage})
  const samples = []
  for (let t = 0; t < 300; t++) {
    const from = (t * 512) % (src.length - 4096)
    const start = process.hrtime.bigint()
    const actual = doc.slice(from, from + 4096)
    const ns = Number(process.hrtime.bigint() - start)
    assert.equal(actual, src.slice(from, from + 4096))
    if (t >= 60) samples.push(ns)
  }
  return samples
}

// Memory of a whole process, in a new one each time so that nothing is left
// over from an earlier run.
function memory(name, {script, module, storage}) {
  const child = fileURLToPath(new URL('memory.mjs', import.meta.url))
  return JSON.parse(execFileSync(process.execPath, ['--expose-gc', child, name, script, module, storage], {encoding: 'utf8'}))
}

// Rotate which variant goes first, so that drift doesn't favor one of them.
function rotated(measure) {
  const samples = variants.map(() => [])
  for (let round = 0; round < rounds; round++) {
    for (let j = 0; j < variants.length; j++) {
      const i = (j + round) % variants.length
      samples[i].push(measure(variants[i]))
    }
  }
  return samples
}

const git = (...args) => execFileSync('git', args, {cwd: root, encoding: 'utf8'}).trim()
const enginePaths = ['crates/engine', 'crates/languages', 'crates/adapters/textify-session']
const engineCommit = git('log', '-1', '--format=%H', '--', ...enginePaths)
assert(engineCommit, `No commit touches ${enginePaths.join(', ')}. Did the crates move?`)
const result = {
  date: new Date().toISOString(),
  commit: git('rev-parse', 'HEAD'),
  engineCommit,
  modified: git('status', '--porcelain') !== '',
  engineModified: git('status', '--porcelain', '--', ...enginePaths) !== '',
  reference: options.reference ? sourceSum : null,
  cpu: cpus()[0].model, cores: cpus().length, memory: totalmem(),
  os: `${type()} ${release()}`, arch: process.arch, node: process.version,
  rust: execFileSync('rustc', ['-V'], {cwd: root, encoding: 'utf8'}).trim(),
  rounds,
  variants: variants.map(({label, module}) => ({label, editorSize: statSync(module).size})),
  moduleSizes: Object.fromEntries(publicModules.map(([name, path]) => [name, statSync(path).size])),
  labels: ['open', 'forward', 'repeat', 'scroll', 'scattered', 'short', 'edit', 'spread', 'after'],
  rows: [], js: [], process: [],
}

const out = resolve(options.out ?? join(work, `${against ?? 'current'}.json`))
mkdirSync(dirname(out), {recursive: true})
for (const name of options.fixture) {
  const doc = fixture(name)
  const mode = variant => variant.mode + languages.indexOf(doc.language)
  for (const [runtime, run] of [['native', native], ['wasm', web]]) {
    console.error(`${name}, ${runtime}`)
    const heap = variants.map(v => run(doc, mode(v), v.build.heap[runtime], true))
    const samples = options['heap-only'] ? null
      : rotated(v => run(doc, mode(v), v.build.time[runtime], false))
    result.rows.push({name, runtime, units: doc.src.length, heap, samples})
  }
  if (!options['heap-only']) {
    console.error(`${name}, JavaScript`)
    result.js.push({name, samples: rotated(v => slices(doc, v))})
    result.process.push({name, samples: rotated(v => memory(name, v))})
  }
  writeFileSync(out, JSON.stringify(result))
}
console.log(report(result))
console.error(`Raw results: ${out}`)
