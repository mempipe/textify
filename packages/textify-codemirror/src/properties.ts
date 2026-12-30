import type { ChangeSpec, EditorState, Text } from '@codemirror/state'
import { childOf, childrenOf, endOf, noteOf, type SyntaxNode } from './syntax'

interface Item {
  from: number
  to: number
  text: string
  /** The line of an item that starts with `-`. */
  row?: SyntaxNode
}

export type Value =
  /** One value on the line of its name. An empty one has no width. */
  | { kind: 'text' | 'date' | 'checkbox'; from: number; to: number; text: string; quote: string }
  /** The lines below `|` or `>`, each after `indent`. */
  | { kind: 'lines'; from: number; to: number; text: string; indent: string }
  /** `end` is where the next item goes. */
  | { kind: 'list'; items: Item[]; end: number }
  /** Anything else is only shown. */
  | { kind: 'yaml'; text: string }

/** A name in frontmatter with its value, which can go on below it. */
export interface Property {
  name: string
  from: number
  /** The end of its last line. */
  to: number
  /** Where a value starts. */
  colon: number
  value: Value
}

const SPACE = /^(?:Indent|Space|Eol|Comment)$/
const tokensOf = (row: SyntaxNode) => row.children!.filter(({ kind }) => !SPACE.test(kind))

/** The text a scalar stands for, or null when it has an escape that JSON doesn't know. */
function decode(raw: string): string | null {
  if (raw.startsWith("'"))
    return /^'(?:[^']|'')*'$/.test(raw) ? raw.slice(1, -1).replaceAll("''", "'") : null
  if (!raw.startsWith('"')) return raw
  try {
    return JSON.parse(raw)
  } catch {
    return null
  }
}

const isDate = (text: string) => {
  if (!/^\d{4}-\d\d-\d\d$/.test(text)) return false
  const time = Date.parse(text)
  return !Number.isNaN(time) && new Date(time).toISOString().startsWith(text)
}

/** Reads the properties of the note's frontmatter, in order. */
export function propertiesOf(state: EditorState): Property[] {
  const { doc } = state
  const properties: Property[] = []
  let rows: SyntaxNode[] = []
  const flush = () => {
    if (rows.length) properties.push(readProperty(doc, rows))
    rows = []
  }
  for (const row of noteOf(state).frontmatter?.children ?? []) {
    if (row.kind === 'Delimiter') continue
    const own = row.kind === 'Entry' || row.kind === 'Unknown'
    if (own && !childOf(row, 'Indent')) flush()
    // What is above the first name, such as a comment, belongs to nothing.
    if (rows.length || row.kind !== 'Trivia') rows.push(row)
  }
  flush()
  return properties
}

function readProperty(doc: Text, rows: SyntaxNode[]): Property {
  const [entry] = rows
  const below = rows.slice(1).filter(({ kind }) => kind !== 'Trivia')
  let last = below.at(-1) ?? entry
  // The empty lines after a block of text are part of it.
  if (childOf(entry, 'Block'))
    for (const row of rows.slice(rows.indexOf(last) + 1)) {
      if (childOf(row, 'Comment')) break
      last = row
    }
  const from = entry.from
  const to = endOf(last)
  const key = childOf(entry, 'Key')
  const colon = childOf(entry, 'Colon')
  const name = key && decode(doc.sliceString(key.from, key.to))
  const value =
    name && colon && entry.kind === 'Entry' && !childOf(entry, 'Indent')
      ? readValue(doc, name, entry, colon.to, below, to)
      : null
  const source =
    name && colon
      ? doc.sliceString(colon.to, to).replace(/^[ \t]*\n?/, '')
      : doc.sliceString(from, to)
  return {
    name: name ?? '',
    from,
    to,
    colon: colon?.to ?? to,
    value: value ?? { kind: 'yaml', text: source },
  }
}

function readValue(
  doc: Text,
  name: string,
  entry: SyntaxNode,
  colon: number,
  below: SyntaxNode[],
  to: number,
): Value | null {
  const [first, ...rest] = tokensOf(entry).slice(2)
  if (first?.kind === 'Block') {
    const header = doc.sliceString(first.from, first.to)
    if (rest.length || !/^[|>][+-]?$/.test(header)) return null
    const start = endOf(entry)
    const top = below[0] && childOf(below[0], 'Indent')
    const indent = top ? doc.sliceString(top.from, top.to) : '  '
    const lines = doc.sliceString(start, to).split('\n').slice(1)
    const text = lines.map((line) => (line.startsWith(indent) ? line.slice(indent.length) : ''))
    return { kind: 'lines', from: start, to, text: text.join('\n'), indent }
  }
  if (first?.kind === 'Open') return below.length ? null : readFlowList(doc, [first, ...rest])
  if (!first && below.length) {
    const items = below.map((row) => {
      const [dash, value, ...more] = tokensOf(row)
      return row.kind === 'Item' && dash.kind === 'Dash' && !more.length
        ? readItem(doc, value, row)
        : null
    })
    return items.every((item) => item !== null) ? { kind: 'list', items, end: to } : null
  }
  if (rest.length || below.length) return null
  // A list is what `tags` always has, so an empty one can take its first.
  if (!first && name.toLowerCase() === 'tags') return { kind: 'list', items: [], end: colon }
  if (!first) return { kind: 'text', from: colon, to: colon, text: '', quote: '' }
  const item = readItem(doc, first)
  if (!item) return null
  const quote = first.kind === 'Quoted' ? doc.sliceString(first.from, first.from + 1) : ''
  const kind = quote
    ? 'text'
    : /^(?:true|false)$/i.test(item.text)
      ? 'checkbox'
      : isDate(item.text)
        ? 'date'
        : 'text'
  return { ...item, kind, quote }
}

function readItem(doc: Text, token: SyntaxNode | undefined, row?: SyntaxNode): Item | null {
  if (!token || !/^(?:Scalar|Quoted)$/.test(token.kind)) return null
  const { from, to } = token
  const text = decode(doc.sliceString(from, to))
  return text === null ? null : { from, to, text, row }
}

/** Reads `[a, b]`. */
function readFlowList(doc: Text, [open, ...tokens]: SyntaxNode[]): Value | null {
  if (doc.sliceString(open.from, open.to) !== '[' || tokens.pop()?.kind !== 'Close') return null
  const items: Item[] = []
  for (let i = 0; i < tokens.length; i += 2) {
    const item = readItem(doc, tokens[i])
    if (!item || (tokens[i + 1] && tokens[i + 1].kind !== 'Comma')) return null
    items.push(item)
  }
  return { kind: 'list', items, end: items.at(-1)?.to ?? open.to }
}

/** Whether YAML reads the text as itself, without quotes around it. */
const isPlain = (text: string) =>
  /^(?:[^\s\p{C}?:,[\]{}#&*!|>'"%@`-]|[-?:](?=[^\s,[\]{}]))/u.test(text) &&
  !/:(?:\s|$)|\s#|\s$|[\p{C}\u2028\u2029]/u.test(text) &&
  // Some readers take these for true, false or nothing.
  !/^(?:yes|no|on|off|y|n|null|~)$/i.test(text)

function write(text: string, quote = '') {
  if (quote === "'" && !/\p{C}/u.test(text)) return `'${text.replaceAll("'", "''")}'`
  return quote || !isPlain(text) ? JSON.stringify(text) : text
}

const writeItem = (text: string) => write(text, /[,[\]{}]/.test(text) ? '"' : '')

/** Changes only what differs, so that people can type in one value together. */
function replace(state: EditorState, from: number, to: number, insert: string): ChangeSpec {
  const old = state.sliceDoc(from, to)
  const most = Math.min(old.length, insert.length)
  let start = 0
  while (start < most && old[start] === insert[start]) start++
  if (/[\uD800-\uDBFF]/.test(old[start - 1])) start--
  let end = 0
  while (end < most - start && old.at(-1 - end) === insert.at(-1 - end)) end++
  if (/[\uDC00-\uDFFF]/.test(old.at(-end)!) && end) end--
  return { from: from + start, to: to - end, insert: insert.slice(start, insert.length - end) }
}

/** Writes a value with the given quotes, or with none if YAML then still reads the same text. */
export function setText(
  state: EditorState,
  { colon, value }: Property,
  text: string,
  quote = 'quote' in value ? value.quote : '',
): ChangeSpec {
  if (value.kind === 'lines') {
    // Spaces before the first line would set the indentation of them all.
    const lines = text.replace(/^[ \t\n]+/, (space) => space.replace(/[^\n]/g, '')).split('\n')
    const insert = text && lines.map((line) => `\n${line && value.indent + line}`).join('')
    return replace(state, value.from, value.to, insert)
  }
  if (value.kind === 'list' || value.kind === 'yaml') return []
  if (!text && !quote) return { from: colon, to: value.to }
  const insert = write(text, quote)
  return replace(state, value.from, value.to, value.from === colon ? ` ${insert}` : insert)
}

export function addItem(state: EditorState, { colon, value }: Property, text: string): ChangeSpec {
  if (value.kind !== 'list') return []
  const { items, end } = value
  const last = items.at(-1)
  if (last?.row) {
    const dash = childOf(last.row, 'Dash')!
    return { from: end, insert: `\n${state.sliceDoc(last.row.from, dash.from)}- ${write(text)}` }
  }
  const item = writeItem(text)
  if (last) return { from: end, insert: `, ${item}` }
  return { from: end, insert: end === colon ? ` [${item}]` : item }
}

export function removeItem({ colon, value }: Property, index: number): ChangeSpec {
  if (value.kind !== 'list' || !value.items[index]) return []
  const { items } = value
  const { from, to, row } = items[index]
  if (row) {
    const line = { from: row.from - 1, to: endOf(row) }
    // Without its last item, the name would have no value instead of a list.
    return items.length > 1 ? line : [{ from: colon, insert: ' []' }, line]
  }
  if (items[index + 1]) return { from, to: items[index + 1].from }
  return { from: items[index - 1]?.to ?? from, to }
}

export const removeProperty = ({ from, to }: Property): ChangeSpec => ({ from, to: to + 1 })

export function addProperty(state: EditorState, name: string): ChangeSpec {
  const end = childrenOf(noteOf(state).frontmatter!, 'Delimiter')[1]
  return { from: end.from, insert: `${write(name, name.includes(':') ? '"' : '')}:\n` }
}
