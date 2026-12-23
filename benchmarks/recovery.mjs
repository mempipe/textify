// Measures JSON edits that break the text, and typing while it is broken.
// README.md explains the tables.
import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {mkdirSync, readFileSync, writeFileSync} from 'node:fs'
import {cpus} from 'node:os'
import {join} from 'node:path'
import {pathToFileURL} from 'node:url'
import {parseArgs} from 'node:util'
import {root, work} from './build.mjs'
import {fixture} from './fixtures.mjs'

const {values: options} = parseArgs({options: {lezer: {type: 'boolean', default: false}}})
const wasm = join(root, 'packages/textify-wasm')
const {openEditor, openJson} = await import(pathToFileURL(join(wasm, 'src/index.mjs')))
const load = name => new WebAssembly.Module(readFileSync(join(wasm, `dist/${name}.wasm`)))
const [editor, json] = [load('editor'), load('json')]

// Lezer and all it depends on. It is installed under target/, so that it stays
// out of the workspace.
const packages = {'@lezer/common': '1.5.7', '@lezer/highlight': '1.2.5', '@lezer/json': '1.0.3', '@lezer/lr': '1.4.14'}
async function openLezer() {
  const dir = join(work, 'lezer')
  mkdirSync(dir, {recursive: true})
  writeFileSync(join(dir, 'package.json'), JSON.stringify({private: true, dependencies: packages}))
  execFileSync('pnpm', ['install', '--ignore-workspace', '--ignore-scripts'], {cwd: dir, stdio: 'inherit'})
  const from = name => import(pathToFileURL(join(dir, 'node_modules/@lezer', name, 'dist/index.js')))
  const [{TreeFragment}, {parser}] = [await from('common'), await from('json')]
  return source => {
    let text, tree, fragments = []
    const parse = next => {
      text = next
      tree = parser.parse(text, fragments)
      fragments = TreeFragment.addTree(tree, fragments)
    }
    parse(source)
    return {
      // The new text is made before the clock starts.
      prepare: ({from, to, insert}) => text.slice(0, from) + insert + text.slice(to),
      edit({from, to, insert}, next) {
        fragments = TreeFragment.applyChanges(fragments, [{fromA: from, toA: to, fromB: from, toB: from + insert.length}])
        parse(next)
      },
      widest() {
        let widest = 0
        tree.iterate({enter: ({type, from, to}) => { if (type.isError) widest = Math.max(widest, to - from) }})
        return widest
      },
      check: expected => assert.equal(tree.length, expected.length),
    }
  }
}

function openTextify(source) {
  const doc = openEditor(editor, source, 'json')
  return {
    prepare() {},
    edit: change => doc.apply([change]),
    // The list of errors stops at 128. The tokens have them all.
    widest: () => doc.tokens().reduce((widest, {kind, from, to}) => kind === 'Invalid' ? Math.max(widest, to - from) : widest, 0),
    check(expected) {
      assert.equal(doc.slice(), expected)
      assert.deepEqual(doc.tokens(), openEditor(editor, expected, 'json').tokens())
    },
  }
}

// How much of the text the same edits parse. It is the same on every run.
function openCounter(source) {
  const doc = openJson(json, source)
  return {prepare() {}, edit: change => doc.edit(change), widest() {}, check() {}, submitted: () => doc.stats().submitted}
}

// Every step's samples, and the longest text one error covers.
function measure(open, {source, at, end}, rounds) {
  const doc = open(source)
  const samples = {break: [], damage: [], end: [], repair: []}
  function edit(from, to, insert) {
    const change = {from, to, insert}
    const next = doc.prepare(change)
    const start = performance.now()
    doc.edit(change, next)
    return doc.submitted ? doc.submitted() : performance.now() - start
  }
  let widest
  for (let round = 0; round < rounds; round++) {
    samples.break.push(edit(at, at + 1, ''))
    if (round === 0) {
      doc.check(source.slice(0, at) + source.slice(at + 1))
      widest = doc.widest()
    }
    samples.damage.push(edit(at, at, 'x'))
    edit(at, at + 1, '')
    samples.end.push(edit(end, end, 'x'))
    edit(end, end + 1, '')
    samples.repair.push(edit(at, at, source[at]))
  }
  doc.check(source)
  return {samples: Object.values(samples), widest}
}

const engines = {Textify: openTextify, ...(options.lezer && {Lezer: await openLezer()})}
// The first rounds let the code warm up.
const [warm, rounds] = [5, 26]
function milliseconds(samples) {
  const time = samples.slice(warm).sort((a, b) => a - b)[(rounds - warm - 1) / 2]
  return time.toFixed(time < 0.1 ? 4 : 2)
}
const table = (head, rows) => [head, head.map((_, i) => i ? '---:' : '---'), ...rows].map(row => `| ${row.join(' | ')} |`).join('\n')

const git = (...args) => execFileSync('git', args, {cwd: root, encoding: 'utf8'}).trim()
console.log(`# Broken JSON\n\n${git('rev-parse', '--short', 'HEAD')}${git('status', '--porcelain') && ', modified'}, ${cpus()[0].model}, Node ${process.version}`)
if (options.lezer) console.log(Object.entries(packages).map(entry => entry.join(' ')).join(', '))

const records = JSON.parse(fixture('JSON pretty').src)
for (const count of [100, 1000, 10000]) {
  const source = JSON.stringify(records.slice(0, count), null, 2)
  const middle = source.indexOf(`Topic ${count / 2}"`)
  const removed = {
    'comma after a string': source.indexOf(',', middle),
    'comma after a number': source.lastIndexOf(',', middle),
    'colon': source.lastIndexOf(':', middle),
    'closing quote': source.indexOf('"', middle),
    '{ of a record': source.lastIndexOf('{', middle),
    '[ of a list': source.indexOf('[', middle),
    '} of a record': source.indexOf('\n  }', middle) + 3,
  }
  const cases = Object.entries(removed).map(([name, at]) => ({name, source, at}))
  // Its `}` ends an object around the list, which misplaces the records after it.
  const outer = '{"r":{"data":'
  cases.push({name: '{ of a nested record', source: `${outer}${source}}}`, at: outer.length + removed['{ of a record']})
  cases.push({name: 'the last ]', source, at: source.length - 1})
  cases.push({name: 'the first { around a list', source: `{"data":${source}}`, at: 0})
  // No line break ends the open string here, so it goes on to the next quote.
  const minified = JSON.stringify(records.slice(0, count))
  const closing = text => text.indexOf('"', text.indexOf(`Topic ${count / 2}"`))
  cases.push({name: 'closing quote, minified', source: minified, at: closing(minified)})
  const unfinished = minified.slice(0, minified.indexOf('"', minified.lastIndexOf('"Topic ') + 1) + 1)
  cases.push({name: 'closing quote, unfinished text', source: unfinished, at: unfinished.length - 1})
  const [time, reach] = [[], []]
  for (const {name, source, at} of cases) {
    const workload = {source, at, end: source.lastIndexOf('Topic ') + 5}
    const widest = []
    for (const [engine, open] of Object.entries(engines)) {
      const result = measure(open, workload, rounds)
      time.push([name, engine, ...result.samples.map(milliseconds)])
      widest.push(result.widest)
    }
    const units = measure(openCounter, workload, 1).samples.flat()
    reach.push([name, ...[...units, ...widest].map(cell => cell.toLocaleString('en'))])
  }
  const steps = ['Delete it', 'Type there', 'Type in the last record', 'Put it back']
  console.log(`\n## ${count.toLocaleString('en')} records, ${source.length.toLocaleString('en')} units`)
  console.log(`\nMilliseconds, median:\n\n${table(['Missing', 'Engine', ...steps], time)}`)
  console.log(`\nUnits Textify parses, and the longest text one error covers:\n\n${table(['Missing', ...steps, ...Object.keys(engines).map(name => `Longest error, ${name}`)], reach)}`)
}
