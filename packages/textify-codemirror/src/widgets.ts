import { isolateHistory } from '@codemirror/commands'
import { Transaction } from '@codemirror/state'
import { type EditorView, WidgetType } from '@codemirror/view'
import type { MarkdownHost } from './host'

export class ListMarker extends WidgetType {
  constructor(readonly label: string) {
    super()
  }
  eq(other: ListMarker) {
    return this.label === other.label
  }
  toDOM() {
    const marker = document.createElement('span')
    marker.className = 'md-list-marker'
    marker.textContent = this.label
    marker.setAttribute('aria-hidden', 'true')
    return marker
  }
  ignoreEvent() {
    return false
  }
}

export class TaskCheckbox extends WidgetType {
  constructor(
    readonly checked: boolean,
    readonly label: string,
    /** The text from the list's mark up to the task's `[`. */
    readonly prefix: string,
  ) {
    super()
  }
  eq(other: TaskCheckbox) {
    return (
      this.checked === other.checked && this.label === other.label && this.prefix === other.prefix
    )
  }
  toDOM(view: EditorView) {
    const input = document.createElement('input')
    input.type = 'checkbox'
    input.className = 'md-task-checkbox'
    input.checked = this.checked
    input.setAttribute('aria-label', `Task: ${this.label}`)
    input.addEventListener('change', () => {
      const { checked } = input
      input.checked = this.checked
      // A read-only document stops typing, not a dispatch.
      if (view.state.readOnly) return
      // The text before a widget that is kept can have moved it.
      const start = view.posAtDOM(input)
      const from = start + this.prefix.length
      if (
        view.state.sliceDoc(start, from) !== this.prefix ||
        !/^\[[ xX]\]$/.test(view.state.sliceDoc(from, from + 3))
      )
        throw new Error('This checkbox no longer matches its task')
      view.dispatch({
        changes: { from: from + 1, to: from + 2, insert: checked ? 'x' : ' ' },
        annotations: [Transaction.userEvent.of('input.task'), isolateHistory.of('full')],
      })
      view.focus()
    })
    return input
  }
}

export class ImagePreview extends WidgetType {
  constructor(
    readonly src: string,
    readonly alt: string,
    /** On a line of its own, below the Markdown that is being edited. */
    readonly below = false,
  ) {
    super()
  }
  eq(other: ImagePreview) {
    return this.src === other.src && this.alt === other.alt && this.below === other.below
  }
  toDOM() {
    const image = document.createElement('img')
    image.className = 'md-image'
    image.src = this.src
    image.alt = this.alt
    if (!this.below) return image
    const wrap = document.createElement('span')
    wrap.className = 'md-image-below'
    wrap.append(image)
    return wrap
  }
  ignoreEvent() {
    return false
  }
}

export class EmbedCard extends WidgetType {
  constructor(
    readonly tone: 'note' | 'placeholder' | 'missing',
    readonly label: string,
    readonly lines: readonly string[] = [],
  ) {
    super()
  }
  eq(other: EmbedCard) {
    return (
      this.tone === other.tone &&
      this.label === other.label &&
      this.lines.join('\n') === other.lines.join('\n')
    )
  }
  toDOM() {
    const card = document.createElement('span')
    card.className = `md-embed md-embed-${this.tone}`
    const label = card.appendChild(document.createElement('span'))
    label.className = 'md-embed-label'
    label.textContent = this.label
    for (const text of this.lines) {
      const line = card.appendChild(document.createElement('span'))
      line.className = 'md-embed-line'
      line.textContent = text
    }
    return card
  }
  ignoreEvent() {
    return false
  }
}

const unmounts = new WeakMap<HTMLElement, () => void>()

/** An embed that the application draws, such as a table, a chart or a note. */
export class LiveEmbed extends WidgetType {
  constructor(
    readonly host: MarkdownHost,
    readonly target: string,
    readonly selector: string | undefined,
  ) {
    super()
  }
  eq(other: LiveEmbed) {
    return this.target === other.target && this.selector === other.selector
  }
  get estimatedHeight() {
    return 240
  }
  toDOM(view: EditorView) {
    const element = document.createElement('div')
    element.className = 'md-embed-live'
    const unmount = this.host.mountEmbed!(this.target, this.selector, element)
    // What the application draws can load later, and CodeMirror has to learn its new height.
    const observer =
      typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(() => view.requestMeasure())
    observer?.observe(element)
    unmounts.set(element, () => {
      observer?.disconnect()
      unmount()
    })
    return element
  }
  destroy(element: HTMLElement) {
    unmounts.get(element)?.()
  }
  // The embed gets its own clicks and keys. An Alt-click edits its Markdown, as it does for a link.
  ignoreEvent(event: Event) {
    return !(event.type === 'mousedown' && (event as MouseEvent).altKey)
  }
}
