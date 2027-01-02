import { type EditorState, StateField, type Text } from '@codemirror/state'
import { type EditorOptions, openVersions, type SyntaxNode, type Version } from '@mempipe/textify'
import { decodeEntity, destination } from './decode'

export type { SyntaxNode }

/** What a whole note defines, read from its tree. */
export interface Note {
  /** The lines of the frontmatter with its two marks, as one block. */
  frontmatter?: SyntaxNode
  /** The blocks that no quote, list or footnote holds, in order. Frontmatter isn't one. */
  blocks: readonly SyntaxNode[]
  /** The address of each `[label]: address`, by `referenceKey`. */
  links: ReadonlyMap<string, string>
  /** The label of each footnote, as a `referenceKey`. */
  footnotes: ReadonlySet<string>
  /** Where each heading starts, by `headingSlug`. */
  headings(): ReadonlyMap<string, number>
}

/** One text's syntax. It is read when something first asks for it, and then kept. */
class Syntax {
  #note?: Note
  constructor(
    readonly version: Version,
    readonly doc: Text,
  ) {}
  get note() {
    return (this.#note ??= readNote(this.version.tree()!, this.doc))
  }
}

/** Follows the document, so every state has the syntax of its own text. */
export const syntaxField = StateField.define<Syntax>({
  create() {
    throw new Error('Use the extensions of markdownEditor')
  },
  update(value, tr) {
    if (!tr.docChanged) return value
    const edits: { from: number; to: number; insert: string }[] = []
    tr.changes.iterChanges((from, to, _from, _to, text) => {
      edits.push({ from, to, insert: text.toString() })
    })
    return new Syntax(value.version.apply(edits), tr.newDoc)
  },
})

export const markdownSyntax = (module: WebAssembly.Module, options?: EditorOptions) =>
  syntaxField.init(
    ({ doc }) => new Syntax(openVersions(module, doc.toString(), 'markdown', options), doc),
  )

export const noteOf = (state: EditorState) => state.field(syntaxField).note

export const childOf = (node: SyntaxNode, kind: string) =>
  node.children?.find((child) => child.kind === kind)

export const childrenOf = (node: SyntaxNode, kind: string) =>
  node.children?.filter((child) => child.kind === kind) ?? []

export const isFence = (node: SyntaxNode) =>
  node.kind === 'Branch' && node.children?.[0].kind === 'Fence'

/**
 * Whether a heading in a list item is only the start of a nested item. After `- a`, a line of `  - `
 * makes `a` a heading in CommonMark, until the nested item has text.
 */
export function isNewBullet(doc: Text, heading: SyntaxNode, parent: SyntaxNode | null) {
  if (heading.kind !== 'SetextHeading' || parent?.kind !== 'Item') return false
  const { from, to } = childOf(heading, 'Underline')!
  return doc.sliceString(from, to).trim() === '-'
}

/**
 * Visits what an element directly holds. A heading's `Branch` also holds what is below the heading,
 * so its children count as the element's own.
 */
export function eachChild(node: SyntaxNode, visit: (child: SyntaxNode) => void) {
  for (const child of node.children ?? [])
    if (child.kind === 'Branch' && !isFence(child)) eachChild(child, visit)
    else visit(child)
}

/** Where an element's text ends, without the line break that is part of a block. */
export function endOf(node: SyntaxNode): number {
  const last = node.children?.at(-1)
  return node.kind === 'Eol' ? node.from : last ? endOf(last) : node.to
}

/** The first and last line of a block, without blank lines after it. */
export function linesOf(doc: Text, node: SyntaxNode) {
  let last = node
  while (last.children?.length)
    last = last.children.findLast(({ kind }) => kind !== 'Trivia') ?? last.children[0]
  return {
    first: doc.lineAt(node.from).number,
    last: doc.lineAt(last.kind === 'Eol' ? last.from : last.to).number,
  }
}

function readNote(tree: SyntaxNode, doc: Text): Note {
  const rows: SyntaxNode[] = []
  const blocks: SyntaxNode[] = []
  const links = new Map<string, string>()
  const footnotes = new Set<string>()
  const headings: SyntaxNode[] = []
  const text = ({ from, to }: SyntaxNode) => doc.sliceString(from, to)
  const labelOf = (node: SyntaxNode) =>
    referenceKey(childrenOf(node, 'Label').map(text).join(' '))
  function visit(node: SyntaxNode) {
    if (node.kind === 'Definition') {
      const url = childOf(node, 'Url')
      const key = labelOf(node)
      // As in CommonMark, the first definition of a label counts.
      if (url && !links.has(key)) links.set(key, destination(text(url)))
    } else if (/^(?:Heading|SetextHeading)$/.test(node.kind)) headings.push(node)
    else if (/^(?:Quote|List|OrderedList|Item|Footnote)$/.test(node.kind)) {
      if (node.kind === 'Footnote') footnotes.add(labelOf(node))
      eachChild(node, visit)
    }
  }
  eachChild(tree, (node) => {
    // Frontmatter's lines are the only YAML here, and its two marks the only `Delimiter`s.
    if (node.language === 'yaml' || node.kind === 'Delimiter') {
      rows.push(node)
      return
    }
    blocks.push(node)
    visit(node)
  })
  let slugs: Map<string, number> | undefined
  return {
    frontmatter: rows.length
      ? {
          kind: 'Frontmatter',
          language: 'yaml',
          from: rows[0].from,
          to: rows.at(-1)!.to,
          children: rows,
        }
      : undefined,
    blocks,
    links,
    footnotes,
    headings() {
      if (slugs) return slugs
      slugs = new Map()
      for (const heading of headings) {
        const slug = headingSlug(headingText(doc, heading))
        // The first heading wins, as an anchor does.
        if (slug && !slugs.has(slug)) slugs.set(slug, heading.from)
      }
      return slugs
    },
  }
}

/** Labels match in any case, and with any space between their words. */
export function referenceKey(label: string) {
  return label.trim().replace(/\s+/g, ' ').toLowerCase()
}

/** What `[[#Next steps]]` and the heading `## Next steps` have in common. */
export function headingSlug(text: string) {
  return text
    .normalize('NFC')
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s-]/gu, '')
    .replace(/\s+/g, '-')
}

/** A heading's words, without its marks, the addresses of its links, and its wiki links. */
function headingText(doc: Text, heading: SyntaxNode): string {
  const read = (node: SyntaxNode): string => {
    if (/^(?:Hashes|Underline|Url|Title|Label|WikiLink)$/.test(node.kind)) return ''
    if (node.children) return node.children.map(read).join('')
    const text = doc.sliceString(node.from, node.to)
    return node.kind === 'Escape' ? text.slice(1) : node.kind === 'Entity' ? decodeEntity(text) : text
  }
  return read(heading)
}
