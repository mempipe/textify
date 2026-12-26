// Reads short random notes with Textify and with Lezer, and shows the shortest
// form of what they read differently.
//   node compare/random.mjs [seed] [count]
import {lezer, textify} from './lezer.mjs'

const parts = [
  '> ', '>', '- ', '- ', '* ', '1. ', '2. ', '  ', '   ', '    ', '\n', '\n', '\n', '\n\n', '# ', '## ', '===\n', '---\n',
  '***\n', '| a | b |\n', '| - | - |\n', '|', '```\n', '```js\n', '~~~\n', '**', '**', '*', '_', '`', '[', '](u)',
  '](u "t")', '![', '\\', 'word', 'text ', 'x', 'a b', ' ', '[a]: b\n', '[a]', '<b>', '<div>', '<!--', '-->', '<https://a.b>',
  '~~', '[ ] ', '  \n', '&amp;', '\t',
]
let seed = Number(process.argv[2] ?? 7)
const count = Number(process.argv[3] ?? 40000)
const random = n => {
  seed = (Math.imul(seed, 1103515245) + 12345) >>> 0
  return (seed >>> 8) % n
}
const print = tree => tree.map(([depth, kind, from, to]) => `${'  '.repeat(depth)}${kind} ${from}${to < 0 ? '' : `-${to}`}`).join('\n')
const differ = text => print(textify(text)) !== print(lezer(text))
// Lezer has no frontmatter.
const front = text => /^---(\r?\n|$)/.test(text)
// An empty item, or a number other than 1, can't end a paragraph in CommonMark.
// Lezer lets it in some places.
const marker = text => /^[ >]*([-*+]|\d+[.)]) *(\n|$)|^[ >]*(0|[2-9]|\d\d+)[.)] /m.test(text)

let same = 0, markers = 0
const others = []
for (let i = 0; i < count; i++) {
  let text = ''
  for (let n = 1 + random(14); n > 0; n--) text += parts[random(parts.length)]
  if (front(text)) text = `x\n\n${text}`
  if (!differ(text)) same++
  else if (marker(text)) markers++
  else others.push(text)
}
console.log(`${count} notes: ${same} the same, ${markers} with such a list marker, ${others.length} others`)

function shorter(text) {
  for (let width = 4; width > 0; width--) {
    for (let i = 0; i + width <= text.length; i++) {
      const next = text.slice(0, i) + text.slice(i + width)
      if (!front(next) && !marker(next) && differ(next)) return next
    }
  }
}
const shortest = new Map()
for (let text of others) {
  for (let next; (next = shorter(text)) !== undefined;) text = next
  shortest.set(text, (shortest.get(text) ?? 0) + 1)
}
for (const [text, times] of [...shortest].sort((a, b) => b[1] - a[1]).slice(0, 8)) {
  console.log(`\n${times}x ${JSON.stringify(text)}\nTextify\n${print(textify(text))}\nLezer\n${print(lezer(text))}`)
}
