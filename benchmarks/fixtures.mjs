// Documents and edit positions. `names` are generated exactly as in the 0.5.0
// archive's bench/pages.mjs and bench/shared.mjs. `gantts` are newer.
// fixtures.test.mjs pins them all.
import assert from 'node:assert/strict'

export const languages = ['plain', 'mermaid', 'markdown', 'json']
export const names = ['Mermaid', 'Markdown', 'JSON minified', 'JSON pretty', 'Markdown Unicode', 'JSON 10MB']
export const gantts = ['Gantt 100', 'Gantt 1,000', 'Gantt 10,000']

function mindmap(count) {
  const nodes = Array.from({length: count}, (_, i) => (i % 10 === 0 ? `    Group ${i}` : `      Topic ${i}`))
  return ['mindmap', '  root((Mempipe))', ...nodes].join('\n') + '\n'
}

function gantt(count) {
  const tags = ['', 'active, ', 'done, ', 'crit, ', 'crit, active, ']
  const lines = ['gantt', '    title Mempipe roadmap', '    dateFormat YYYY-MM-DD', '    excludes weekends']
  for (let i = 0; i < count; i++) {
    if (i % 10 === 0) lines.push(`    section Part ${i / 10}`)
    const start = i % 10 === 0 ? '2026-01-05' : `after t${i - 1}`
    lines.push(`    Topic ${i} : ${tags[i % 5]}t${i}, ${start}, ${1 + i % 4}d`)
  }
  return lines.join('\n') + '\n'
}

function markdown() {
  const fence = '```'
  return Array.from({length: 500}, (_, i) => [
    `# Part ${i}`,
    ...Array.from({length: 9}, (_, j) => `Paragraph ${i} / ${j}`),
    `${fence}mermaid`, 'mindmap', '  root((Diagram))', '    a[Node]', '    b[Other]', fence,
    'After the diagram.', '', '## Notes', 'More notes.',
  ].join('\n') + '\n').join('')
}

function json({indent = 0, body = ''}) {
  const rows = Array.from({length: 10000}, (_, i) => ({
    id: 100000 + i,
    name: `Topic ${i}`,
    meta: {active: true, tags: ['a', 'b']},
    ...(body && {body}),
  }))
  return JSON.stringify(rows, null, indent)
}

const sources = {
  'Mermaid': () => ['mermaid', 'Topic ', mindmap(10000)],
  'Markdown': () => ['markdown', 'Paragraph ', markdown()],
  'JSON minified': () => ['json', 'Topic ', json({})],
  'JSON pretty': () => ['json', 'Topic ', json({indent: 2})],
  'Markdown Unicode': () => ['markdown', 'Paragraph ', markdown().replaceAll('Paragraph ', 'Paragraph 你好🌎 ')],
  'JSON 10MB': () => ['json', 'Topic ', json({body: 'x'.repeat(980)})],
  'Gantt 100': () => ['mermaid', 'Topic ', gantt(100)],
  'Gantt 1,000': () => ['mermaid', 'Topic ', gantt(1000)],
  'Gantt 10,000': () => ['mermaid', 'Topic ', gantt(10000)],
}

// `middle` is where local typing happens. `edits` holds 512 labels across the
// document, in a permuted order. They are distinct when the document has 512
// labels or more. `expected` is the text after all 512 are changed.
export function fixture(name) {
  const [language, label, src] = sources[name]()
  const points = Array.from(src.matchAll(new RegExp(label, 'g')), match => match.index + 5)
  const middle = points[Math.floor(points.length / 2)]
  const edits = Array.from({length: 512}, (_, j) =>
    points[Math.floor((((j * 317) % 512 + 0.5) * points.length) / 512)])
  assert.equal(new Set(edits).size, Math.min(512, points.length))
  // Reads are 4,096 units long, so a shorter document can't be measured.
  assert(src.length > 4096)
  const units = src.split('')
  for (const at of edits) {
    assert.equal(src[at], src[middle])
    units[at] = 'X'
  }
  return {name, language, src, middle, edits, expected: units.join('')}
}
