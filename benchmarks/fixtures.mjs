// Documents and edit positions, generated exactly as in the 0.5.0 archive's
// bench/pages.mjs and bench/shared.mjs. fixtures.test.mjs pins their contents.
import assert from 'node:assert/strict'

export const languages = ['plain', 'mermaid', 'markdown', 'json']
export const names = ['Mermaid', 'Markdown', 'JSON minified', 'JSON pretty', 'Markdown Unicode', 'JSON 10MB']

function mindmap(count) {
  const nodes = Array.from({length: count}, (_, i) => (i % 10 === 0 ? `    Group ${i}` : `      Topic ${i}`))
  return ['mindmap', '  root((Mempipe))', ...nodes].join('\n') + '\n'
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
}

// `middle` is where local typing happens. `edits` holds 512 distinct labels
// across the document, in a permuted order. `expected` is the text after all
// 512 are changed.
export function fixture(name) {
  const [language, label, src] = sources[name]()
  const points = Array.from(src.matchAll(new RegExp(label, 'g')), match => match.index + 5)
  const middle = points[Math.floor(points.length / 2)]
  const edits = Array.from({length: 512}, (_, j) =>
    points[Math.floor((((j * 317) % 512 + 0.5) * points.length) / 512)])
  assert.equal(new Set(edits).size, 512)
  const units = src.split('')
  for (const at of edits) {
    assert.equal(units[at], src[middle])
    units[at] = 'X'
  }
  return {name, language, src, middle, edits, expected: units.join('')}
}
