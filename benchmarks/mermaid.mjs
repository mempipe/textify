// Times Textify and Mermaid's own parser on the same diagrams. README.md explains
// the table.
import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync} from 'node:fs'
import {createRequire} from 'node:module'
import {cpus} from 'node:os'
import {dirname, join} from 'node:path'
import {pathToFileURL} from 'node:url'
import {root, work} from './build.mjs'
import {fixture} from './fixtures.mjs'

const wasm = join(root, 'packages/textify-wasm')
const {openEditor} = await import(pathToFileURL(join(wasm, 'src/index.mjs')))
const module = new WebAssembly.Module(readFileSync(join(wasm, 'dist/editor.wasm')))

// Installed under target/, so that it stays out of the workspace.
const version = '11.17.2'
const dir = join(work, `mermaid-${version}`)
const entry = join(dir, 'node_modules/mermaid/dist/mermaid.core.mjs')
if (!existsSync(entry)) {
  mkdirSync(dir, {recursive: true})
  writeFileSync(join(dir, 'package.json'), JSON.stringify({private: true, dependencies: {mermaid: version}}))
  // From the repository, where its version of pnpm is set.
  execFileSync('pnpm', ['--dir', dir, 'install', '--ignore-workspace', '--ignore-scripts'], {cwd: root, stdio: 'inherit'})
}
const {default: mermaid} = await import(pathToFileURL(entry))
// It takes at most 500 links by default. The first call registers the kinds of diagram.
mermaid.initialize({maxEdges: 100_000, maxTextSize: 10_000_000})
await mermaid.parse('sequenceDiagram\n')
// Cleaning a label needs a browser. Without it, Mermaid does less than in one.
const purifier = dirname(createRequire(realpathSync(entry)).resolve('dompurify'))
const {default: purify} = await import(pathToFileURL(join(purifier, 'purify.es.mjs')))
Object.assign(purify, {addHook() {}, sanitize: text => text})

// One message in five is in a block with two parts, and one in ten has a note.
function sequence(count) {
  const lines = ['sequenceDiagram', '  participant W as Web app', '  participant A as API', '  participant D as Data']
  for (let i = 0; i < count; i++) {
    if (i % 10 === 4) lines.push(`  alt Case ${i}`)
    if (i % 10 === 5) lines.push('  else Another')
    lines.push(`  ${'WAD'[i % 3]}${['->>', '-->>', '-)'][i % 3]}${'ADW'[i % 3]}: Topic ${i}`)
    if (i % 10 === 5) lines.push('  end')
    if (i % 10 === 8) lines.push(`  Note over W,A: Note ${i}`)
  }
  return lines.join('\n') + '\n'
}
// One link in three has text, and one in ten is in a subgraph. Each has a node of its own.
function flowchart(count) {
  const lines = ['flowchart LR', '  n0[Start]']
  for (let i = 0; i < count; i++) {
    if (i % 10 === 4) lines.push(`  subgraph s${i} [Part ${i}]`)
    lines.push(`  n${i >> 1} -->${i % 3 ? '' : '|yes|'} n${i + 1}${['[', '(', '{'][i % 3]}Topic ${i}${[']', ')', '}'][i % 3]}`)
    if (i % 10 === 4) lines.push('  end')
  }
  return lines.join('\n') + '\n'
}
const diagrams = [100, 1000, 10000].flatMap(count => {
  const size = count.toLocaleString('en')
  return [
    {name: `Sequence, ${size} messages`, text: sequence(count), count, kind: 'Arrow', read: db => db.getMessages().filter(m => m.from && m.message?.startsWith?.('Topic'))},
    {name: `Flowchart, ${size} links`, text: flowchart(count), count, kind: 'Arrow', read: db => db.getEdges()},
    // Mermaid needs a browser to read a title.
    {name: `Gantt, ${size} tasks`, text: fixture(`Gantt ${size}`).src.replace(/ *title .*\n/, ''), count, kind: 'Name'},
  ]
})

const median = list => list.toSorted((a, b) => a - b)[list.length >> 1]
// Runs for half a second, after a first part that lets the code warm up.
async function time(run) {
  const samples = []
  for (const end = performance.now() + 700, warm = end - 500; performance.now() < end || samples.length < 3;) {
    const start = performance.now()
    await run(samples.length)
    const took = performance.now() - start
    if (start > warm) samples.push(took)
  }
  return median(samples)
}

// Mermaid's parser without what it stores for drawing. Most of that time goes to
// merging its settings again for each message.
async function grammar(text) {
  const {parser} = await mermaid.mermaidAPI.getDiagramFromText(text)
  const none = () => ({})
  // A flowchart's header is only read as one the first time.
  const lex = {firstGraph: () => true}
  // The parser of flowcharts is around another one.
  const inner = parser.parser ?? parser
  inner.yy = new Proxy(inner.yy, {get: (db, key) => key === 'lex' ? lex : typeof db[key] === 'function' ? none : db[key]})
  return () => parser.parse(text)
}

const show = ms => ms.toFixed(ms < 0.1 ? 3 : ms < 10 ? 2 : 0)
const rows = []
for (const {name, text, count, kind, read} of diagrams) {
  assert.equal(openEditor(module, text, 'mermaid').tokens().filter(t => t.kind === kind).length, count)
  assert.deepEqual(openEditor(module, text, 'mermaid').diagnostics(), [])
  if (read) assert.equal(read((await mermaid.mermaidAPI.getDiagramFromText(text)).db).length, count)

  const at = text.indexOf(`Topic ${count / 2}`) + 5
  const typed = text.slice(0, at) + 'x' + text.slice(at)
  const screen = [Math.max(0, at - 1000), Math.min(text.length, at + 1000)]
  const doc = openEditor(module, text, 'mermaid')
  const edit = i => {
    doc.apply([i % 2 ? {from: at, to: at + 1, insert: ''} : {from: at, to: at, insert: 'x'}])
    doc.tokens(...screen)
    doc.diagnostics()
  }
  let edits = 0
  rows.push([name,
    await time(() => openEditor(module, text, 'mermaid')),
    await time(() => openEditor(module, text, 'mermaid').tree()),
    await time(await grammar(text)),
    await time(() => mermaid.parse(text)),
    await time(() => edit(edits++)),
    await time(i => mermaid.parse(i % 2 ? text : typed)),
  ])
}
const git = (...args) => execFileSync('git', args, {cwd: root, encoding: 'utf8'}).trim()
console.log(`# Textify and Mermaid ${version}\n\n${git('rev-parse', '--short', 'HEAD')}${git('status', '--porcelain') && ', modified'}, ${cpus()[0].model}, Node ${process.version}\n\nMilliseconds, median:\n`)
const head = ['Diagram', 'Open, Textify', 'Open and read the tree, Textify', 'Mermaid, grammar only', 'Open, Mermaid', 'Type a letter, Textify', 'Type a letter, Mermaid']
console.log([head, head.map((_, i) => i ? '---:' : '---'), ...rows.map(([name, ...times]) => [name, ...times.map(show)])].map(row => `| ${row.join(' | ')} |`).join('\n'))
