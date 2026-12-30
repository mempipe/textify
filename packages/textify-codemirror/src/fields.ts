import type { EditorState, StateEffect } from '@codemirror/state'
import { type EditorView, runScopeHandlers } from '@codemirror/view'

/** What a drawn block does when an arrow key enters it from the line above or below. */
export const entrances = new WeakMap<Element, (forward: boolean) => void>()

export function element<K extends keyof HTMLElementTagNameMap>(
  parent: HTMLElement,
  tag: K,
  className = '',
  text = '',
) {
  const node = parent.appendChild(document.createElement(tag))
  if (className) node.className = className
  node.textContent = text
  return node
}

/** A button that leaves the focus in the field it acts on, unless it is reached with a key. */
export function button(parent: HTMLElement, text: string, label: string, press: () => void) {
  const node = element(parent, 'button', '', text)
  node.type = 'button'
  if (label) node.title = label
  if (label) node.setAttribute('aria-label', label)
  node.addEventListener('mousedown', (event) => event.preventDefault())
  node.addEventListener('click', press)
  return node
}

export const isFocused = (node: HTMLElement) =>
  node.contains((node.getRootNode() as Document | ShadowRoot).activeElement)

/** Runs after the focus has left a node that is still in the page. */
export function onLeave(node: HTMLElement, leave: () => void) {
  // CodeMirror can be the one that removes the node, and takes no edit until it is done.
  node.addEventListener('focusout', ({ relatedTarget }) => {
    if (node.contains(relatedTarget as Node | null)) return
    queueMicrotask(() => {
      if (node.isConnected && !isFocused(node)) leave()
    })
  })
}

/** A text area that is as high as its text, and writes on each key. */
export function textField(parent: HTMLElement, multiline: boolean, write: (text: string) => void) {
  // The box behind the text area has the same text, and gives it its height.
  const box = element(parent, 'div', 'md-field')
  const area = element(box, 'textarea')
  area.rows = 1
  let writing = false
  const set = (text: string) => {
    if (area.value !== text) area.value = text
    box.dataset.text = text
  }
  area.addEventListener('input', () => {
    const text = multiline ? area.value : area.value.replace(/\s*\n\s*/g, ' ')
    set(text)
    writing = true
    write(text)
    writing = false
  })
  return {
    area,
    /** Shows a text, unless it is the answer to what is being typed. */
    show(text: string) {
      if (!writing) set(text)
      return !writing
    },
  }
}

/** The key that goes from a text to its toolbar. */
export const isToolbarKey = (event: KeyboardEvent) => event.altKey && event.key === 'F10'

/** Whether an arrow key has nowhere left to go in a field. */
export function atEdge(field: Element, key: string) {
  if (!(field instanceof HTMLTextAreaElement)) return field.matches('[type=checkbox], button')
  const { selectionStart: start, selectionEnd: end, value, clientHeight } = field
  const upOrDown = key === 'ArrowUp' || key === 'ArrowDown'
  if (upOrDown && !(clientHeight > 1.5 * parseFloat(getComputedStyle(field).lineHeight))) return true
  return start === end && start === (key === 'ArrowUp' || key === 'ArrowLeft' ? 0 : value.length)
}

/** Puts the caret on the line after a drawn block, or before it. Returns whether there is one. */
export function leave(
  view: EditorView,
  { from, to }: { from: number; to: number },
  forward: boolean,
  effects: StateEffect<unknown>[] = [],
) {
  const anchor = forward ? to + 1 : from - 1
  if (anchor < 0 || anchor > view.state.doc.length) return false
  view.dispatch({ selection: { anchor }, effects, scrollIntoView: true, userEvent: 'select' })
  view.focus()
  return true
}

/**
 * Gives undo and save to the note, which knows what was typed in a field. Returns whether the event
 * was one of them.
 */
export function noteKeys(view: EditorView, event: KeyboardEvent) {
  if (!(event.metaKey || event.ctrlKey) || !/^[zys]$/i.test(event.key)) return false
  if (runScopeHandlers(view, event, 'editor')) event.preventDefault()
  return true
}

/** Whether the line below a drawn block is empty, and so has room for its actions. */
export function hasRoom({ doc }: EditorState, end: number) {
  const next = doc.lineAt(end).number + 1
  return next > doc.lines || !doc.line(next).text.trim()
}

/** The line of actions below a drawn block, which shows while the block has the focus. */
export function actionLine(parent: HTMLElement, label: string) {
  const line = element(parent, 'div', 'md-actions')
  line.setAttribute('role', 'toolbar')
  line.setAttribute('aria-label', label)
  const buttons = () =>
    Array.from(line.querySelectorAll('button')).filter(
      (node) => !node.disabled && !node.closest('[hidden]'),
    )
  // Safari doesn't go to buttons with Tab.
  line.addEventListener('keydown', (event) => {
    const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0
    if (!step) return
    event.preventDefault()
    const all = buttons()
    all[all.indexOf(event.target as HTMLButtonElement) + step]?.focus()
  })
  return {
    line,
    enter: () => buttons()[0]?.focus(),
    group(name: string) {
      const group = element(line, 'span', 'md-action-group')
      element(group, 'span', 'md-action-name', name)
      return group
    },
  }
}
