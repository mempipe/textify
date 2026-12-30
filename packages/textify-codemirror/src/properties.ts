import type { ChangeSpec, EditorState, Text } from '@codemirror/state'
import { lines, replace } from './change'
import { childOf, childrenOf, endOf, noteOf, type SyntaxNode } from './syntax'

interface Range {
  from: number
  to: number
}

interface Item extends Range {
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
  /** Anything else is only shown. `pairs` are the names below it, if each has a text. */
  | { kind: 'yaml'; text: string; pairs: [string, string][] | null }

/** A name in frontmatter with its value, which can go on below it. */
export interface Property {
  name: string
  from: number
  /** The end of its last line. */
  to: number
  /** Its name as it is written, with quotes. */
  key: Range
  /** Where a value starts. */
  colon: number
  /** What is after the name on its line, without a comment. */
  inline: Range
  /** The end of the line of the name. */
  line: number
  value: Value
}

const SPACE = /^(?:Indent|Space|Eol|Comment)$/
const tokensOf = (row: SyntaxNode) => row.children!.filter(({ kind }) => !SPACE.test(kind))
/** Also when that is a mistake. One without spaces is where some are missing. */
const isIndented = (row: SyntaxNode) =>
  row.children!.some(({ kind, from, to }) => /^(?:Wrong)?Indent$/.test(kind) && from < to)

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

/** What YAML takes a text without quotes for. */
const kindOf = (text: string) =>
  /^(?:true|false)$/i.test(text) ? 'checkbox' : isDate(text) ? 'date' : 'text'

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
    if (own && !isIndented(row)) flush()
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
  // What the lines above it are missing can come before the name.
  const tokens = colon ? tokensOf(entry).filter(({ from }) => from >= colon.to) : []
  const value =
    name && colon && entry.kind === 'Entry' && !isIndented(entry)
      ? readValue(doc, name, entry, tokens, colon.to, below, to)
      : null
  const source =
    name && colon
      ? doc.sliceString(colon.to, to).replace(/^[ \t]*\n?/, '')
      : doc.sliceString(from, to)
  const start = colon?.to ?? to
  return {
    name: name ?? '',
    from,
    to,
    key: key ?? { from, to: from },
    colon: start,
    inline: { from: tokens[0]?.from ?? start, to: tokens.at(-1)?.to ?? start },
    line: endOf(entry),
    value: value ?? { kind: 'yaml', text: source, pairs: tokens.length ? null : readPairs(doc, below) },
  }
}

/** Reads the names and texts below a name, if there is nothing else. */
function readPairs(doc: Text, below: SyntaxNode[]) {
  const pairs = below.map((row): [string, string] | null => {
    const [key, colon, value, ...more] = tokensOf(row)
    const item = colon?.kind === 'Colon' && !more.length ? readItem(doc, value) : null
    const name = item && decode(doc.sliceString(key.from, key.to))
    return name ? [name, item.text] : null
  })
  return pairs.length && pairs.every((pair) => pair !== null) ? pairs : null
}

function readValue(
  doc: Text,
  name: string,
  entry: SyntaxNode,
  [first, ...rest]: SyntaxNode[],
  colon: number,
  below: SyntaxNode[],
  to: number,
): Value | null {
  if (first?.kind === 'Block') {
    const header = doc.sliceString(first.from, first.to)
    if (rest.length || !/^[|>][+-]?$/.test(header)) return null
    if (below.some(({ kind }) => kind !== 'Text')) return null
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
  return { ...item, kind: quote ? 'text' : kindOf(item.text), quote }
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
    const indent = state.sliceDoc(last.row.from, dash.from)
    return { from: end, insert: lines(`\n${indent}- ${write(text)}`) }
  }
  const item = writeItem(text)
  if (last) return { from: end, insert: `, ${item}` }
  return { from: end, insert: end === colon ? ` [${item}]` : item }
}

export function removeItem({ colon, inline, value }: Property, index: number): ChangeSpec {
  if (value.kind !== 'list' || !value.items[index]) return []
  const { items } = value
  const { from, to, row } = items[index]
  if (row) {
    const line = { from: row.from - 1, to: endOf(row) }
    // Without its last item, the name would have no value instead of a list.
    return items.length > 1 ? line : [{ from: colon, insert: ' []' }, line]
  }
  if (items[index + 1]) return { from, to: items[index + 1].from }
  if (index) return { from: items[index - 1].to, to }
  // Up to the bracket, because a comma without an item is an error.
  return { from, to: inline.to - 1 }
}

export type Type = 'text' | 'date' | 'checkbox' | 'list'

/** The type of a value, or null when it is only shown. */
export const typeOf = ({ value: { kind } }: Property): Type | null =>
  kind === 'yaml' ? null : kind === 'lines' ? 'text' : kind

/** The text of a value. The items of a list have commas between them. */
export const textOf = ({ value }: Property) =>
  value.kind === 'list' ? value.items.map(({ text }) => text).join(', ') : value.text

/**
 * Writes a value again as another type. Null when the text says no day, which someone has to pick.
 */
export function setType(
  state: EditorState,
  property: Property,
  type: Type,
  text = textOf(property),
): ChangeSpec | null {
  const { name, value, colon, inline, line, to } = property
  let insert: string
  if (type === 'list') {
    const items = text.split(value.kind === 'lines' ? '\n' : ',').map((item) => item.trim())
    insert = `[${items.filter(Boolean).map(writeItem).join(', ')}]`
  } else if (type === 'checkbox') insert = String(text.toLowerCase() === 'true')
  else if (type === 'date') {
    if (!isDate(text)) return null
    insert = text
  } else if (text) insert = write(text, kindOf(text) === 'text' ? '' : '"')
  // An empty `tags` is a list.
  else insert = name.toLowerCase() === 'tags' ? '""' : ''
  const from = insert ? inline.from : colon
  return [
    replace(state, from, inline.to, insert && from === colon ? ` ${insert}` : insert),
    { from: line, to },
  ]
}

const writeName = (name: string) => write(name, name.includes(':') ? '"' : '')

export const renameProperty = (state: EditorState, { key }: Property, name: string) =>
  replace(state, key.from, key.to, writeName(name))

export const removeProperty = ({ from, to }: Property): ChangeSpec => ({ from, to: to + 1 })

export function addProperty(state: EditorState, name: string): ChangeSpec {
  const end = childrenOf(noteOf(state).frontmatter!, 'Delimiter')[1]
  return { from: end.from, insert: lines(`${writeName(name)}:\n`) }
}
