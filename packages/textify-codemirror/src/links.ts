import type { EditorState } from '@codemirror/state'
import { EditorView } from '@codemirror/view'
import { destination } from './decode'
import type { MarkdownHost } from './host'
import { childOf, childrenOf, headingSlug, noteOf, referenceKey, type SyntaxNode } from './syntax'

/** Marks a link that a click opens. */
const FOLLOW = 'md-follow'

export interface Look {
  className: string
  attributes?: Record<string, string>
}

/** The `[` and `]` around a link's text, and its address if there is one. */
export interface LinkParts {
  textFrom: number
  textTo: number
  marks: readonly SyntaxNode[]
  url: string | undefined
}

/** Reads a link or an image. It has no address when the note doesn't define its label. */
export function linkParts(state: EditorState, node: SyntaxNode): LinkParts {
  const marks = childrenOf(node, 'LinkMark')
  const [open, close, next] = marks
  const text = (from: number, to: number) => state.sliceDoc(from, to)
  let url: string | undefined
  if (next && text(next.from, next.to) === '(') {
    const address = childOf(node, 'Url')
    if (address) url = destination(text(address.from, address.to))
  } else {
    const labels = childrenOf(node, 'Label')
    const label = labels.length
      ? labels.map(({ from, to }) => text(from, to)).join(' ')
      : text(open.to, close.from)
    url = noteOf(state).links.get(referenceKey(label))
  }
  return { textFrom: open.to, textTo: close.from, marks, url }
}

/** How a link to an address looks, and whether a click opens it. */
export function linkLook(host: MarkdownHost, url: string, revealed = false): Look {
  // Markdown that shows is being edited, so a click there places the caret.
  if (revealed || !host.openLink || !host.canOpenLink?.(url)) return { className: 'md-link' }
  const external = /^(?:https?:)?\/\//i.test(url) ? ' md-link-external' : ''
  return { className: `md-link ${FOLLOW}${external}`, attributes: { 'data-link-url': url } }
}

/** The class of a hashtag, a mention or an extension. */
export const nameClass = ({ kind }: SyntaxNode) => `md-${kind.toLowerCase()}`

/** The parts of a wiki link or an embed. Each is where it is, or undefined. */
export interface WikiParts {
  target: string
  fragment: string | undefined
  alias: string | undefined
  /** What a link shows: its alias, or its page and heading. */
  shownFrom: number
  shownTo: number
}

/** Reads a wiki link or an embed. Null when it ends in an empty heading or alias. */
export function wikiParts(state: EditorState, node: SyntaxNode): WikiParts | null {
  const marks = childrenOf(node, 'LinkMark')
  const close = marks[marks.length - 1]
  const text = (from: number, to: number) => state.sliceDoc(from, to)
  const read = (kind: string) => {
    const part = childOf(node, kind)
    return part && text(part.from, part.to)
  }
  const middle = marks.slice(1, -1)
  const hash = middle.find(({ from, to }) => text(from, to) === '#')
  // In a table, the mark is `\|`.
  const pipe = middle.find(({ from, to }) => text(from, to).endsWith('|'))
  const target = read('Target') ?? ''
  const fragment = read('Fragment')
  const alias = pipe && text(pipe.to, close.from)
  if ((hash && !fragment) || (pipe && !alias)) return null
  const shownFrom = pipe ? pipe.to : target ? marks[0].to : hash!.to
  return { target, fragment, alias, shownFrom, shownTo: close.from }
}

/** How a wiki link looks, and whether a click opens a page or a heading of this note. */
export function wikiLook(
  state: EditorState,
  host: MarkdownHost,
  { target, fragment }: WikiParts,
  revealed = false,
): Look {
  const missing = target !== '' && (host.resolveWiki?.(target).status ?? 'missing') === 'missing'
  const opens =
    !revealed &&
    !missing &&
    (target
      ? Boolean(host.openWiki)
      : fragment !== undefined && noteOf(state).headings().has(headingSlug(fragment)))
  return {
    className: `${missing ? 'md-wiki-missing' : 'md-wiki'}${opens ? ` ${FOLLOW}` : ''}`,
    attributes: {
      'data-wiki-target': target,
      ...(fragment === undefined ? {} : { 'data-wiki-fragment': fragment }),
    },
  }
}

/** Whether a link opens. */
export const canFollow = (link: Element) => link.classList.contains(FOLLOW)

/** Opens the link at `target`, if there is one that opens. */
export function follow(view: EditorView, host: MarkdownHost, target: EventTarget | null) {
  const link = target instanceof Element ? target.closest<HTMLElement>(`.${FOLLOW}`) : null
  if (!link) return false
  const { wikiTarget, wikiFragment, linkUrl } = link.dataset
  if (linkUrl !== undefined) host.openLink?.(linkUrl)
  else if (wikiTarget) host.openWiki?.(wikiTarget, wikiFragment)
  else {
    const pos = noteOf(view.state).headings().get(headingSlug(wikiFragment ?? ''))
    if (pos === undefined) return false
    view.dispatch({
      selection: { anchor: pos },
      effects: EditorView.scrollIntoView(pos, { y: 'start', yMargin: 24 }),
      userEvent: 'select',
    })
    view.focus()
  }
  return true
}
