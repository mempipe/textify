// The time that moving the caret and typing take in a note of 5,000 lines. Times mean nothing on a
// busy machine, so this only runs with `pnpm run bench`.
import { expect, test } from 'vitest'
import { fileListHost } from '../src/index'
import { createEditor } from './setup'

/** Sections that each have most of what the editor formats. */
function largeNote(sections: number) {
  const section = (n: number) => `## Section ${n}

Keep the **important thought ${n}** close, leave *room to wonder*, and use \`code ${n}\`.
See [the guide](https://example.invalid/${n}), [[Field guide]], [[#Section ${n}]] and [[missing ${n}]].

- [ ] Revisit item ${n}
- [x] Keep detail ${n}
- Plain bullet with ~~struck~~ text

> A quote for section ${n}.

\`\`\`ts
const value${n} = notes.filter((note) => note.worthKeeping)
\`\`\`

| Note | Status |
| :--- | ---: |
| [[Field guide]] [[#Section ${n}]] | **kept** |
| Row ${n} | \`draft\` |

`
  return Array.from({ length: sections }, (_, n) => section(n)).join('')
}

function measure(positions: number[], act: (anchor: number) => void) {
  const times = positions.map((anchor) => {
    const start = performance.now()
    act(anchor)
    return performance.now() - start
  })
  times.sort((a, b) => a - b)
  return { median: times[times.length >> 1], p95: times[Math.floor(times.length * 0.95)] }
}

test.skipIf(!process.env.TEXTIFY_BENCH)('a note of 5,000 lines', () => {
  const doc = largeNote(250)
  const parent = document.body.appendChild(document.createElement('div'))
  const host = fileListHost([{ path: 'Field guide.md' }])
  const { view } = createEditor(parent, doc, undefined, host)
  expect(view.state.doc.lines).toBeGreaterThanOrEqual(5000)
  const positions = Array.from({ length: 200 }, (_, i) => (i * 7919) % doc.length)
  const caret = (anchor: number) => view.dispatch({ selection: { anchor } })
  const type = (anchor: number) =>
    view.dispatch({
      changes: { from: anchor, insert: 'x' },
      selection: { anchor: anchor + 1 },
    })
  positions.slice(0, 20).forEach(caret)
  const result = { caret: measure(positions, caret), typing: measure(positions, type) }
  process.stdout.write(`${JSON.stringify(result)}\n`)
  view.destroy()
  for (const { median, p95 } of Object.values(result)) {
    expect(median).toBeLessThan(8)
    expect(p95).toBeLessThan(16)
  }
})
