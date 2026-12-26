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
  Strikethrough: 'Strikethrough', Autolink: 'Autolink', LinkReference: 'Definition',
}
for (let i = 1; i <= 6; i++) same[`ATXHeading${i}`] = 'Heading'
const inline = new Set(['Emphasis', 'Strong', 'Strikethrough', 'CodeSpan', 'Link', 'Image', 'Autolink', 'Cell', 'Paragraph'])

// HTML has other names in Lezer for some of its sorts, and a task is around its
// text there.
Object.assign(same, {HTMLBlock: 'HtmlBlock', CommentBlock: 'HtmlBlock', ProcessingInstructionBlock: 'HtmlBlock', Task: 'Paragraph'})

export function lezer(text, tree = parser.parse(text)) {
  const out = []
  const skipped = n => n.name === 'CodeBlock' && !text.slice(n.from, n.to).trim()
  let depth = 0
  tree.iterate({
    enter(n) {
      const kind = same[n.name]
      // Lezer reads blank text after a mark as code.
      if (!kind || skipped(n)) return
      // It starts some lists at the space before them.
      const from = n.from + text.slice(n.from, n.to).search(/\S|$/)
      out.push([depth++, kind, from, inline.has(kind) ? from + text.slice(from, n.to).trimEnd().length : -1])
    },
    leave(n) {
      if (same[n.name] && !skipped(n)) depth--
    },
  })
  return out
}
export function textify(text, session = openEditor(module, text, 'markdown')) {
  const out = []
  const kinds = new Set(Object.values(same))
  const walk = (n, depth, last) => {
    const fence = n.kind === 'Branch' && n.children.find(c => c.children).kind === 'Fence'
    const kind = fence ? 'Fence' : n.kind === 'Fence' ? '' : n.kind
    // Lines of indented code are one block.
    if (n.language === 'markdown' && kinds.has(kind) && !(kind === 'Indented' && last === 'Indented')) {
      const from = n.from + text.slice(n.from, n.to).search(/\S|$/)
      out.push([depth++, kind, from, inline.has(kind) ? from + text.slice(from, n.to).trimEnd().length : -1])
    }
    let before
    for (const c of n.children) {
      if (!c.children) continue
      walk(c, depth, before)
      if (c.kind !== 'Trivia') before = c.kind
    }
  }
  walk(session.tree(), 0)
  return out
}
