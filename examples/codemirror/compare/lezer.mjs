// Reads a document with Textify and with Lezer, and gives both trees in one form:
// the elements both have, with where each starts, and where inline ones end.
import {readFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {openEditor} from '@mempipe/textify'
import {parser} from './parser.mjs'

const wasm = fileURLToPath(import.meta.resolve('@mempipe/textify/editor.wasm'))
export const module = new WebAssembly.Module(readFileSync(wasm))
export {parser}
const same = {
  Blockquote: 'Quote', BulletList: 'List', OrderedList: 'OrderedList', ListItem: 'Item', Paragraph: 'Paragraph',
  SetextHeading1: 'SetextHeading', SetextHeading2: 'SetextHeading', FencedCode: 'Fence', CodeBlock: 'Indented',
  HorizontalRule: 'Rule', Table: 'Table', TableHeader: 'TableHeader', TableRow: 'TableRow', TableCell: 'Cell',
  Emphasis: 'Emphasis', StrongEmphasis: 'Strong', InlineCode: 'CodeSpan', Link: 'Link', Image: 'Image',
}
for (let i = 1; i <= 6; i++) same[`ATXHeading${i}`] = 'Heading'
const inline = new Set(['Emphasis', 'Strong', 'CodeSpan', 'Link', 'Image', 'Cell', 'Paragraph'])

export function lezer(text, tree = parser.parse(text)) {
  const out = []
  let depth = 0
  tree.iterate({
    enter(n) {
      const kind = same[n.name]
      if (!kind) return
      // Lezer also calls `[text]` alone a link. It needs a definition for that.
      if (/Link|Image/.test(n.name) && !n.node.getChild('URL') && !/\]\(\s*(<>)?\s*\)$/.test(text.slice(n.from, n.to))) return
      // Lezer starts some lists at the space before them, and reads blank text
      // after a mark as code.
      const from = n.from + text.slice(n.from, n.to).search(/\S|$/)
      if (kind === 'Indented' && from === n.to) return
      out.push([depth++, kind, from, inline.has(kind) ? n.to : -1])
    },
    leave(n) {
      if (same[n.name] && !(n.name === 'CodeBlock' && !text.slice(n.from, n.to).trim()) && !( /Link|Image/.test(n.name) && !n.node.getChild('URL') && !/\]\(\s*(<>)?\s*\)$/.test(text.slice(n.from, n.to)))) depth--
    },
  })
  return out
}
export function textify(text, session = openEditor(module, text, 'markdown')) {
  const out = []
  const kinds = new Set(Object.values(same))
  const walk = (n, depth, last) => {
    if (n.language === 'markdown' && kinds.has(n.kind)) {
      // A fence is a group of lines, and its opening line stands for it. Lines of
      // indented code are one block.
      const closing = n.kind === 'Fence' && n.children.some(c => c.kind === 'EndFence')
      if (!closing && !(n.kind === 'Indented' && last === 'Indented')) {
        const code = n.kind === 'Indented' && n.children.find(c => c.kind === 'Indented')
        const at = code ? code.from : n.from
        out.push([depth++, n.kind, at + text.slice(at, n.to).search(/\S|$/), inline.has(n.kind) ? n.to : -1])
      }
    }
    let before
    for (const c of n.children) {
      if (!c.children) continue
      walk(c, depth, before)
      if (c.kind !== 'Trivia') before = c.kind
    }
  }
  walk(session.nodes(), 0)
  return out
}
