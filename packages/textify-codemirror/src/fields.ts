import { ChangeSet, type EditorState, type StateEffect } from '@codemirror/state'
import { type EditorView, runScopeHandlers } from '@codemirror/view'
import { difference } from './change'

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
export function button(
  parent: HTMLElement,
  text: string,
  label: string,
  press: (event: MouseEvent) => void,
) {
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
    const { value, selectionStart, selectionEnd } = area
    if (value !== text) {
      area.value = text
      // Another person can change the text, and the caret stays at its letter.
      const change = ChangeSet.of(difference(value, text), value.length)
      area.setSelectionRange(change.mapPos(selectionStart), change.mapPos(selectionEnd))
    }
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

/** Whether an arrow key has nowhere left to go in a field. */
export function atEdge(field: Element, key: string) {
  // In a date, the arrow keys change the day.
  if (!(field instanceof HTMLTextAreaElement)) return !field.matches('[type=date]')
  const { selectionStart: start, selectionEnd: end, value, clientHeight } = field
  const upOrDown = key === 'ArrowUp' || key === 'ArrowDown'
  if (upOrDown && !(clientHeight > 1.5 * parseFloat(getComputedStyle(field).lineHeight))) return true
  return start === end && start === (key === 'ArrowUp' || key === 'ArrowLeft' ? 0 : value.length)
}

/**
 * Goes on after a drawn block or before it: into the block that is drawn there, or with the caret on
 * the line. Returns whether there is one.
 */
export function leave(
  view: EditorView,
  block: HTMLElement,
  { from, to }: { from: number; to: number },
  forward: boolean,
  effects: StateEffect<unknown>[] = [],
) {
  const next = forward ? block.nextElementSibling : block.previousElementSibling
  const enter = next && entrances.get(next)
  if (enter) {
    enter(forward)
    return true
  }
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

/** Whether the line below a drawn block is empty, and so has room for what is shown there. */
export function hasRoom({ doc }: EditorState, end: number) {
  const next = doc.sliceString(end, end + 2)
  return next.length < 2 || next === '\n\n'
}

export const isMac = /Mac|iP/.test(globalThis.navigator?.platform ?? '')

/** The key that opens the menu of what is being edited, as it does elsewhere. */
export const isMenuKey = (event: KeyboardEvent) =>
  event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')

export interface MenuItem {
  text: string
  run: () => void
  disabled?: boolean
  danger?: boolean
  /** Set when the item is one of a choice. */
  checked?: boolean
  /** The keys that do the same. */
  keys?: string
  /** The class of a picture that is shown instead of the text. */
  icon?: string
}

export interface MenuGroup {
  title?: string
  items: MenuItem[]
}

interface MenuOptions {
  /** Opens above the button if there is room, so that what is below it stays in sight. */
  above?: boolean
  /** Whether a key opened it. */
  byKey?: boolean
  /** Is told which item the pointer or the focus is on. */
  point?: (item: MenuItem | null) => void
  /** Goes to the menu beside this one. */
  turn?: () => void
  /** What gets the focus back. Without it, what had the focus in the block, or the note. */
  back?: HTMLElement
}

interface OpenMenu {
  trigger: HTMLElement
  previous: Element | null
  close: (goBack?: boolean) => void
}

const menus = new WeakMap<HTMLElement, OpenMenu>()

export const isMenuOpen = (block: HTMLElement) => menus.has(block)
export const closeMenu = (block: HTMLElement) => menus.get(block)?.close()

/** Opens the menu of a button in a drawn block, or closes it if it is open. */
export function openMenu(
  view: EditorView,
  block: HTMLElement,
  trigger: HTMLElement,
  groups: MenuGroup[],
  { above = false, byKey = false, point, turn, back }: MenuOptions = {},
) {
  const open = menus.get(block)
  open?.close(open.trigger === trigger)
  if (open?.trigger === trigger) return
  const root = block.getRootNode() as Document | ShadowRoot
  const previous = open?.previous ?? root.activeElement
  const menu = element(block, 'div', 'md-menu')
  menu.setAttribute('role', 'menu')
  menu.setAttribute('aria-label', trigger.getAttribute('aria-label') ?? '')
  menu.tabIndex = -1

  const close = (goBack = false) => {
    menus.delete(block)
    trigger.setAttribute('aria-expanded', 'false')
    point?.(null)
    menu.remove()
    if (!goBack) return
    if (back) back.focus()
    else if (previous instanceof HTMLElement && block.contains(previous)) previous.focus()
    else view.focus()
  }
  menus.set(block, { trigger, previous, close })
  // A menu always has the focus. A press on its button leaves it there, and closes the menu itself.
  onLeave(menu, close)
  trigger.setAttribute('aria-expanded', 'true')

  for (const { title, items } of groups) {
    const icons = items.some(({ icon }) => icon)
    const group = element(menu, 'div', icons ? 'md-menu-group md-menu-icons' : 'md-menu-group')
    group.setAttribute('role', 'group')
    if (title) {
      group.setAttribute('aria-label', title)
      element(group, 'span', 'md-menu-title', title)
    }
    for (const item of items) {
      const node = button(group, item.icon ? '' : item.text, item.icon ? item.text : '', () => {
        close()
        item.run()
      })
      node.setAttribute('role', item.checked === undefined ? 'menuitem' : 'menuitemradio')
      if (item.checked !== undefined) node.setAttribute('aria-checked', String(item.checked))
      node.disabled = item.disabled ?? false
      if (item.danger) node.className = 'md-menu-danger'
      if (item.icon) node.className = `md-icon ${item.icon}`
      if (item.keys) element(node, 'kbd', '', item.keys)
      node.addEventListener('mouseenter', () => point?.(item))
      node.addEventListener('focus', () => point?.(item))
    }
  }
  const nodes = Array.from(menu.querySelectorAll('button')).filter((node) => !node.disabled)
  menu.addEventListener('keydown', (event) => {
    const { key } = event
    const at = nodes.indexOf(event.target as HTMLButtonElement)
    const beside = (event.target as HTMLElement).closest('.md-menu-icons') !== null
    const go = (step: number) => {
      // Before the first, when the menu itself has the focus.
      const from = at < 0 && step < 0 ? 0 : at
      nodes[(from + step + nodes.length) % nodes.length].focus()
    }
    if (key === 'Escape' || key === 'Tab') close(true)
    else if (key === 'ArrowDown') go(1)
    else if (key === 'ArrowUp') go(-1)
    else if (key === 'ArrowLeft' || key === 'ArrowRight') {
      if (beside) go(key === 'ArrowRight' ? 1 : -1)
      else turn?.()
    } else return
    event.preventDefault()
    event.stopPropagation()
  })

  const { left, width, top } = block.getBoundingClientRect()
  const at = trigger.getBoundingClientRect()
  const start = above ? at.left + at.width / 2 - menu.offsetWidth / 2 : at.left
  const space = at.top - Math.max(0, view.scrollDOM.getBoundingClientRect().top)
  const up = above && space > menu.offsetHeight + 8
  menu.style.left = `${Math.max(4, Math.min(start - left, width - menu.offsetWidth - 4))}px`
  menu.style.top = `${(up ? at.top - menu.offsetHeight - 4 : at.bottom + 4) - top}px`
  // The menu has the focus even without a key, so that Escape closes it.
  const first = byKey ? nodes[0] : menu
  first.focus({ preventScroll: true })
  menu.scrollIntoView?.({ block: 'nearest' })
}
