import type { EditorState, Range } from '@codemirror/state'
import {
  Decoration,
  type DecorationSet,
  type EditorView,
  ViewPlugin,
  type ViewUpdate,
  type WidgetType,
} from '@codemirror/view'
import { autolinkAddress } from './decode'
import { userPlace } from './caret'
import { isConcealed, lineTouches, refreshed } from './hidden-lines'
import type { MarkdownHost } from './host'
import {
  follow,
  linkLook,
  linkParts,
  type Look,
  nameClass,
  type WikiParts,
  wikiLook,
  wikiParts,
} from './links'
import {
  childOf,
  childrenOf,
  eachChild,
  endOf,
  isNewBullet,
  linesOf,
  noteOf,
  referenceKey,
  type SyntaxNode,
} from './syntax'
import { isStruck } from './table'
import { EmbedCard, ImagePreview, ListMarker, LiveEmbed, TaskCheckbox } from './widgets'

const IMAGE = /\.(?:avif|gif|jpe?g|png|svg|webp)$/i

function embedWidget(host: MarkdownHost, { target, fragment }: WikiParts, below: boolean) {
  const file = host.resolveWiki?.(target) ?? { status: 'missing' }
  if (file.status === 'missing') return new EmbedCard('missing', `Unresolved embed: ${target}`)
  if (file.status === 'pending') return new EmbedCard('placeholder', target, ['Resolving…'])
  const image = IMAGE.test(file.path)
  if (image && file.imageSrc) return new ImagePreview(file.imageSrc, target, below)
  if (!image && host.mountEmbed) return new LiveEmbed(host, target, fragment)
  if (file.text !== undefined)
    return new EmbedCard('note', `Embed · ${file.path}`, file.text.split('\n'))
  return new EmbedCard('placeholder', file.path, fragment ? [fragment] : [])
}

const CLASSES: Record<string, string> = {
  Emphasis: 'md-em',
  Strong: 'md-strong',
  Strikethrough: 'md-strike',
  CodeSpan: 'md-code',
}

const YAML_MARK = /^(?:Dashes|Colon|Dash|Comma|Open|Close|Block|Marker|Comment)$/

/** Formats what is in or beside the range, and hides the marks of what the caret doesn't touch. */
export function decorations(
  state: EditorState,
  host: MarkdownHost,
  range: { from: number; to: number },
): DecorationSet {
  const { doc } = state
  const note = noteOf(state)
  const ranges: Range<Decoration>[] = []
  const touches = lineTouches(state)
  // A caret at either edge counts, so Backspace or Delete there never removes a hidden mark.
  const reveals = state.field(userPlace) === 'text'
  const inlineTouches = (from: number, to: number) =>
    reveals &&
    state.selection.ranges.some((range) =>
      range.empty ? from <= range.head && range.head <= to : range.from < to && range.to > from,
    )
  // A caret after a bullet is in the item's text, so the bullet stays.
  const bulletTouches = (from: number, to: number) =>
    reveals &&
    state.selection.ranges.some((range) =>
      range.empty ? from <= range.head && range.head < to : range.from < to && range.to > from,
    )
  const oneLine = ({ from, to }: SyntaxNode) => doc.lineAt(from).to >= to
  // `- [?]` and `- []` look like a task and aren't one, so their marks stay.
  const almostTask = (pos: number) =>
    /^\s*(?:[-+*]|\d+[.)])\s+(?:\[[^ xX]?\](?:\s|$)|\[[ xX]\]$)/.test(doc.lineAt(pos).text)

  const hide = (from: number, to: number, widget?: WidgetType) => {
    if (from < to) ranges.push(Decoration.replace({ widget }).range(from, to))
  }
  const mark = (from: number, to: number, look: string | Look) => {
    const { className, attributes } = typeof look === 'string' ? { className: look } : (look as Look)
    if (from < to) ranges.push(Decoration.mark({ class: className, attributes }).range(from, to))
  }
  const line = (pos: number, className: string) =>
    ranges.push(Decoration.line({ class: className }).range(doc.lineAt(pos).from))
  const lines = (node: SyntaxNode, className: string) => {
    const { first, last } = linesOf(doc, node)
    for (let number = first; number <= last; number++)
      ranges.push(Decoration.line({ class: className }).range(doc.line(number).from))
  }

  function code(first: number, last: number, hidden = false) {
    // A hidden fence is at the start of the first line of code, so that is where its look goes.
    const bottom = hidden ? last - 1 : last
    for (let number = first; number <= bottom; number++) {
      if (hidden && number === first + 1) continue
      const top = number === first
      const end = number === bottom || (hidden && top && bottom === first + 1)
      const className = `md-codeblock${top ? ' md-codeblock-first' : ''}${end ? ' md-codeblock-last' : ''}`
      ranges.push(Decoration.line({ class: className }).range(doc.line(number).from))
    }
  }

  /** Decorates a node. Returns whether to go on with its children. */
  function enter(node: SyntaxNode, parent: SyntaxNode | null): boolean {
    const { kind, from } = node
    switch (kind) {
      case 'Text':
      case 'Eol':
      case 'Trivia':
      case 'Indent':
        return false
      case 'HtmlBlock':
        lines(node, 'md-html-block')
        return false
      case 'Definition':
        lines(node, 'md-linkdef')
        return false
      case 'Html':
        mark(from, node.to, 'md-html')
        return false
      case 'Branch': {
        const { first, last } = linesOf(doc, node)
        code(first, last, parent === null && isConcealed(state, node, touches))
        return false
      }
      case 'Table':
        if (parent === null && isConcealed(state, node, touches)) return false
        for (const child of node.children!) {
          if (child.kind === 'TableHeader') line(child.from, 'md-table-line md-table-header')
          else if (child.kind === 'Delimiters') line(child.from, 'md-table-line md-table-divider')
          else if (child.kind === 'TableRow') line(child.from, 'md-table-line')
        }
        break
      case 'CellMark':
        mark(from, node.to, 'md-table-pipe')
        return false
    }
    if (almostTask(from)) return true
    const to = endOf(node)
    switch (kind) {
      case 'Heading': {
        const marks = childrenOf(node, 'Hashes')
        mark(from, to, `md-h${marks[0].to - marks[0].from}`)
        if (!touches(from, to))
          for (const { from, to: end } of marks)
            hide(from, end + /^[ \t]*/.exec(state.sliceDoc(end, to))![0].length)
        return true
      }
      case 'SetextHeading': {
        if (isNewBullet(doc, node, parent)) return true
        // hidden-lines.ts hides the underline.
        const underline = childOf(node, 'Underline')!
        const level = state.sliceDoc(underline.from, underline.from + 1) === '=' ? 1 : 2
        mark(from, doc.lineAt(underline.from).from - 1, `md-h${level}`)
        return true
      }
      case 'QuoteMark':
        line(from, 'md-quote')
        if (!touches(from, to)) hide(from, to + (state.sliceDoc(to, to + 1) === ' ' ? 1 : 0))
        return false
      case 'ListMark':
        listMark(node, parent!)
        return false
      case 'Emphasis':
      case 'Strong':
      case 'Strikethrough':
      case 'CodeSpan':
        // What spans two lines stays Markdown.
        if (!oneLine(node)) return false
        if (kind === 'Strikethrough' && !isStruck(node)) return true
        mark(from, to, CLASSES[kind])
        if (!inlineTouches(from, to))
          for (const child of node.children!)
            if (/^(?:EmphasisMark|StrikeMark|CodeMark)$/.test(child.kind)) hide(child.from, child.to)
        return true
      case 'Link':
        link(node)
        return true
      case 'Autolink': {
        const url = childOf(node, 'Url')!
        const revealed = inlineTouches(from, to)
        const address = autolinkAddress(state.sliceDoc(url.from, url.to))
        mark(url.from, url.to, linkLook(host, address, revealed))
        if (!revealed) {
          hide(from, url.from)
          hide(url.to, to)
        }
        return false
      }
      case 'WikiLink': {
        const parts = wikiParts(state, node)
        if (!parts) return false
        const revealed = inlineTouches(from, to)
        mark(parts.shownFrom, parts.shownTo, wikiLook(state, host, parts, revealed))
        if (!revealed) {
          hide(from, parts.shownFrom)
          hide(parts.shownTo, to)
        }
        return false
      }
      case 'Hashtag':
      case 'Mention':
      case 'Extension':
        mark(from, to, nameClass(node))
        return false
      case 'Image':
        image(node)
        return false
      case 'Embed':
        embed(node, parent)
        return false
      case 'FootnoteReference': {
        const label = childOf(node, 'Label')!
        if (!note.footnotes.has(referenceKey(state.sliceDoc(label.from, label.to)))) return false
        mark(from, to, 'md-footnote-ref')
        if (!inlineTouches(from, to)) hide(from + 1, from + 2)
        return false
      }
      case 'Footnote': {
        lines(node, 'md-footnote-def')
        mark(from, childrenOf(node, 'LinkMark')[1].to, 'md-footnote-label')
        if (!touches(from, to)) hide(from + 1, from + 2)
        return true
      }
    }
    return true
  }

  function listMark(node: SyntaxNode, item: SyntaxNode) {
    const { from, to } = node
    const paragraph = childOf(item, 'Paragraph')
    const task = paragraph?.children![0]
    if (task?.kind === 'TaskMark') {
      // The bullet and the brackets are one unit.
      if (inlineTouches(from, task.to)) return
      const checked = state.sliceDoc(task.from + 1, task.from + 2) !== ' '
      const label = state.sliceDoc(task.to, endOf(paragraph!)).trim()
      hide(from, task.to, new TaskCheckbox(checked, label, state.sliceDoc(from, task.from)))
      return
    }
    const label = state.sliceDoc(from, to)
    const bullet = /^[-+*]$/.test(label)
    if (!(bullet ? bulletTouches : touches)(from, to))
      hide(from, to, new ListMarker(bullet ? '•' : label))
  }

  function link(node: SyntaxNode) {
    const { from, to } = node
    const { textFrom, textTo, marks, url } = linkParts(state, node)
    // Without an address, the brackets are only text.
    if (url === undefined || !oneLine(node)) return
    const revealed = inlineTouches(from, to)
    mark(textFrom, textTo, linkLook(host, url, revealed))
    if (!revealed) {
      hide(from, textFrom)
      hide(textTo, to)
      return
    }
    const address = childOf(node, 'Url')
    mark(from, textFrom, 'md-link-mark')
    mark(textTo, marks[1].to, 'md-link-mark')
    if (address) {
      for (const { from, to } of marks.slice(2)) mark(from, to, 'md-link-mark')
      mark(address.from, address.to, 'md-link-url')
    } else mark(marks[1].to, to, 'md-link-mark')
  }

  function image(node: SyntaxNode) {
    const { from, to } = node
    const { textFrom, textTo, url } = linkParts(state, node)
    const source = url !== undefined && oneLine(node) ? host.imageSource?.(url) : null
    if (!source) return
    const revealed = touches(from, to)
    const widget =
      typeof source === 'string'
        ? new ImagePreview(source, state.sliceDoc(textFrom, textTo), revealed)
        : new EmbedCard('missing', `Unresolved embed: ${url}`)
    // The image stays below its line while that is edited.
    if (revealed) ranges.push(Decoration.widget({ widget, side: 1 }).range(doc.lineAt(to).to))
    else hide(from, to, widget)
  }

  function embed(node: SyntaxNode, parent: SyntaxNode | null) {
    const { from, to } = node
    const parts = wikiParts(state, node)
    if (
      parent?.kind !== 'Paragraph' ||
      !parts?.target ||
      parts.alias !== undefined ||
      parts.fragment?.includes(':')
    )
      return
    const revealed = touches(from, to)
    const widget = embedWidget(host, parts, revealed)
    if (revealed) ranges.push(Decoration.widget({ widget, side: 1 }).range(to))
    else hide(from, to, widget)
  }

  function visit(siblings: readonly SyntaxNode[], parent: SyntaxNode | null) {
    for (let i = 0; i < siblings.length; i++) {
      const node = siblings[i]
      let last = node
      // Each line of indented code is a node of its own.
      if (node.kind === 'Indented')
        for (let next = i + 1; next < siblings.length; next++) {
          const { kind } = siblings[next]
          if (kind === 'Indented') {
            i = next
            last = siblings[next]
          } else if (!/^(?:Indent|Trivia|QuoteMark)$/.test(kind)) break
        }
      if (last.to < range.from || node.from > range.to) continue
      if (node.kind === 'Indented')
        code(doc.lineAt(node.from).number, doc.lineAt(endOf(last)).number)
      else if (enter(node, parent) && node.children) {
        const children: SyntaxNode[] = []
        eachChild(node, (child) => children.push(child))
        visit(children, node)
      }
    }
  }
  const { frontmatter } = note
  const rows = frontmatter && !isConcealed(state, frontmatter, touches) ? frontmatter.children! : []
  for (const row of rows) {
    if (row.to < range.from || row.from > range.to) continue
    line(row.from, 'md-frontmatter')
    for (const { kind, from, to } of row.children!)
      if (kind === 'Key') mark(from, to, 'md-frontmatter-key')
      else if (YAML_MARK.test(kind)) mark(from, to, 'md-frontmatter-mark')
  }
  visit(note.blocks, null)
  return Decoration.set(ranges, true)
}

export const preview = (host: MarkdownHost) =>
  ViewPlugin.fromClass(
    class {
      decorations: DecorationSet
      constructor(view: EditorView) {
        this.decorations = decorations(view.state, host, view.viewport)
      }
      update(update: ViewUpdate) {
        if (
          update.docChanged ||
          update.selectionSet ||
          update.viewportChanged ||
          update.transactions.some(refreshed)
        )
          this.decorations = decorations(update.state, host, update.view.viewport)
      }
    },
    {
      decorations: (plugin) => plugin.decorations,
      eventHandlers: {
        // A click opens a link, and an Alt-click edits it.
        mousedown(event, view) {
          if (event.button !== 0 || event.altKey || !follow(view, host, event.target)) return false
          event.preventDefault()
          return true
        },
      },
    },
  )

/** Marks the editor while Alt is held, so that links show the cursor an Alt-click edits with. */
export const altCursor = ViewPlugin.fromClass(
  class {
    // The mouse also tells, for a key that was pressed while the window was in the background.
    readonly sync = (event: KeyboardEvent | MouseEvent) =>
      this.view.dom.toggleAttribute('data-alt', event.altKey)
    readonly release = () => this.view.dom.removeAttribute('data-alt')
    constructor(readonly view: EditorView) {
      const win = view.dom.ownerDocument.defaultView
      win?.addEventListener('keydown', this.sync)
      win?.addEventListener('keyup', this.sync)
      win?.addEventListener('blur', this.release)
    }
    destroy() {
      const win = this.view.dom.ownerDocument.defaultView
      win?.removeEventListener('keydown', this.sync)
      win?.removeEventListener('keyup', this.sync)
      win?.removeEventListener('blur', this.release)
      this.release()
    }
  },
  {
    eventHandlers: {
      mousemove(event) {
        this.sync(event)
      },
    },
  },
)
