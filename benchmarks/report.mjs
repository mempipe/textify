// Turns raw results into Markdown. Run it on a saved file, or let run.mjs call it.
import {readFileSync} from 'node:fs'
import {resolve} from 'node:path'
import {fileURLToPath} from 'node:url'

// Nearest rank within a round, then the median of the rounds.
const rank = (values, p) => [...values].sort((a, b) => a - b)[Math.ceil(values.length * p) - 1]
const across = (rounds, p) => rank(rounds.map(samples => rank(samples, p)), 0.5)

const operations = {
  open: ['Open, ms', 1e6],
  forward: ['First pass, µs', 1e3],
  repeat: ['Same window again, µs', 1e3],
  scroll: ['Overlapping scroll, µs', 1e3],
  scattered: ['Scattered windows, µs', 1e3],
  short: ['Short reads, µs', 1e3],
  edit: ['Local typing, µs', 1e3],
  spread: ['512 distributed edits, µs', 1e3],
  after: ['Scroll after those edits, µs', 1e3],
}
const digits = value => value.toFixed(value < 10 ? 2 : 1)
const mib = bytes => (bytes / 2 ** 20).toFixed(3)
const count = value => value.toLocaleString('en-US')
const table = (headers, rows) => [
  headers, headers.map((_, i) => (i ? '---:' : '---')), ...rows,
].map(cells => `| ${cells.join(' | ')} |`).join('\n')

export function report(result) {
  const lines = []
  const add = (...text) => lines.push(...text, '')
  const last = result.variants.length - 1
  const others = result.variants.slice(0, last).map(({label}, i) => [label, i])
  const pair = fn => [0.5, 0.95].map(p => digits(fn(p))).join(' / ')
  const runtimes = [['native', 'Native'], ['wasm', 'Wasm']]
  const rowsOf = runtime => result.rows.filter(row => row.runtime === runtime)

  add('## Environment')
  add([
    `- Date: ${result.date.slice(0, 10)}`,
    `- Machine: ${result.cpu}, ${result.cores} cores, ${Math.round(result.memory / 2 ** 30)} GiB, ${result.os} ${result.arch}`,
    `- Tools: ${result.rust}, Node ${result.node}`,
    `- Commit: ${result.commit}${result.modified ? ', with local changes' : ''}`,
    `- Engine last changed in: ${result.engineCommit}${result.engineModified ? ', with local changes' : ''}`,
    ...(result.reference ? [`- Reference sources: ${result.reference}`] : []),
    `- Rounds: ${result.rounds}`,
  ].join('\n'))

  add('## Wasm size')
  add(table(['Module', 'Bytes'], [
    ...Object.entries(result.moduleSizes).map(([name, size]) => [`${name}.wasm`, count(size)]),
    ...others.map(([label, i]) => [`editor.wasm, ${label}`, count(result.variants[i].editorSize)]),
  ]))

  if (result.js.length) {
    for (const [runtime, title] of runtimes) {
      const rows = rowsOf(runtime)
      const at = (row, i, key, p) => across(row.samples[i].map(round => round[result.labels.indexOf(key)]), p)
      add(`## ${title}, p50 / p95`)
      add(table(['Operation', ...rows.map(row => row.name)], Object.entries(operations).map(([key, [label, unit]]) =>
        [label, ...rows.map(row => pair(p => at(row, last, key, p) / unit))])))
      for (const [label, i] of others) {
        add(`### ${title}, time relative to ${label}, p50 / p95`)
        add(table(['Operation', ...rows.map(row => row.name)], Object.entries(operations).map(([key, [name]]) =>
          [name.split(',')[0], ...rows.map(row => pair(p => at(row, last, key, p) / at(row, i, key, p)))])))
      }
    }
    add('## JavaScript slice, p50 / p95')
    add(table(['Editor', ...result.js.map(row => row.name)], [
      ...result.variants.map(({label}, i) => [`${label}, µs`, ...result.js.map(row => pair(p => across(row.samples[i], p) / 1e3))]),
      ...others.map(([label, i]) => [`Relative to ${label}`,
        ...result.js.map(row => pair(p => across(row.samples[last], p) / across(row.samples[i], p)))]),
    ]))
  }

  for (const [runtime, title] of runtimes) {
    const rows = rowsOf(runtime)
    const measures = [
      ['Live after opening, MiB', heap => heap[0], mib],
      ['Peak while opening, MiB', heap => heap[1], mib],
      ['Peak during a full scan, above live, bytes', heap => heap[3] - heap[0], count],
      ['Kept after the scan, bytes', heap => heap[2] - heap[0], count],
      ['Live after 1,000 local edits, MiB', heap => heap[4], mib],
      ['Live after 512 distributed edits, MiB', heap => heap[5], mib],
    ]
    add(`## ${title} Rust heap`)
    add(table(['Requested bytes', ...rows.map(row => row.name)], measures.flatMap(([label, value, format]) => [
      [label, ...rows.map(row => format(value(row.heap[last])))],
      ...others.map(([other, i]) => [`↳ ${other}`, ...rows.map(row => format(value(row.heap[i])))]),
    ])))
  }

  if (result.process.length) {
    const measures = ['JS heap after opening', 'Resident memory after opening', 'Wasm memory capacity after opening',
      'JS heap after 512 edits', 'Resident memory after 512 edits', 'Wasm memory capacity after 512 edits']
    add('## Process memory with the JavaScript editor, MiB')
    add(table(['Growth from before opening', ...result.process.map(row => row.name)], measures.flatMap((label, m) =>
      [[last, label], ...others.map(([other, i]) => [i, `↳ ${other}`])].map(([i, text]) =>
        [text, ...result.process.map(row => (across(row.samples[i].map(round => [round[m]]), 0.5) / 2 ** 20).toFixed(2))]))))
  }
  return lines.join('\n').trimEnd()
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (!process.argv[2]) throw new Error('Pass the JSON file of a run')
  console.log(report(JSON.parse(readFileSync(process.argv[2], 'utf8'))))
}
