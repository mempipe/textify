import { isolateHistory } from '@codemirror/commands'
import { type ChangeSpec, type EditorState, Transaction } from '@codemirror/state'
import { type EditorView, WidgetType } from '@codemirror/view'
import { dispatchEdit } from './change'
import { drawnBlocks, inBlock, leave, noteKeys, userPlace } from './caret'
import {
  atEdge,
  button,
  closeMenu,
  element,
  isFocused,
  isMenuKey,
  isMenuOpen,
  type MenuGroup,
  onLeave,
  openMenu,
  textField,
} from './fields'
import {
  addItem,
  addProperty,
  propertiesOf,
  type Property,
  removeItem,
  removeProperty,
  renameProperty,
  setText,
  setType,
  textOf,
  type Type,
  typeOf,
} from './properties'
import { endOf, noteOf } from './syntax'

const forms = new WeakMap<HTMLElement, Form>()

/** The frontmatter as fields. Its text is the only copy: a field writes to it as you type. */
class PropertiesWidget extends WidgetType {
  constructor(
    readonly source: string,
    readonly properties: readonly Property[],
    readonly readOnly: boolean,
  ) {
    super()
  }
  eq(other: PropertiesWidget) {
    return this.source === other.source && this.readOnly === other.readOnly
  }
  get estimatedHeight() {
    return Math.ceil(this.properties.length / 2) * 52 + 48
  }
  toDOM(view: EditorView) {
    const form = new Form(view)
    form.show(this)
    forms.set(form.dom, form)
    return form.dom
  }
  // Keeps the field that someone is typing in.
  updateDOM(dom: HTMLElement) {
    const form = forms.get(dom)
    form?.show(this)
    return form !== undefined
  }
  ignoreEvent() {
    return true
  }
}

export function propertiesWidget(state: EditorState) {
  const frontmatter = noteOf(state).frontmatter!
  const end = endOf(frontmatter)
  const source = state.sliceDoc(frontmatter.from, end)
  return new PropertiesWidget(source, propertiesOf(state), state.readOnly)
}

/** Shows a day as people write it. YAML's own form is only in the field. */
const showDate = (text: string) =>
  new Date(text).toLocaleDateString(undefined, {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
    timeZone: 'UTC',
  })

const TYPES: [Type, string][] = [
  ['text', 'Text'],
  ['date', 'Date'],
  ['checkbox', 'Checkbox'],
  ['list', 'List'],
]

class Row {
  readonly dom = document.createElement('div')
  readonly kind: Property['value']['kind']
  readonly name: HTMLButtonElement
  private readonly field: HTMLElement
  private control?: HTMLElement
  private sync: () => void = () => {}
  /** Whether the value has another type now, and the field in use can't stay. */
  private outdated = false

  constructor(
    readonly form: Form,
    readonly key: string,
    public property: Property,
  ) {
    this.kind = property.value.kind
    this.dom.className = 'md-property'
    this.name = button(this.dom, property.name, '', ({ detail }) =>
      form.openMenu(this, detail === 0),
    )
    this.name.className = 'md-property-name'
    this.name.setAttribute('aria-haspopup', 'menu')
    this.name.setAttribute('aria-expanded', 'false')
    this.field = element(this.dom, 'div', 'md-property-value')
    if (this.kind === 'yaml') this.yaml()
    else if (this.kind === 'list') this.list()
    else if (this.kind === 'text' || this.kind === 'lines') this.text()
    else this.input(this.kind)
    this.show(property)
  }

  /** Whether the row can show this value. A text that is being typed can look like another type. */
  fits({ value: { kind } }: Property) {
    if (this.outdated) return false
    if (kind === this.kind) return true
    return this.kind === 'text' && /^(?:date|checkbox)$/.test(kind) && isFocused(this.field)
  }

  show(property: Property) {
    this.property = property
    this.name.disabled = this.form.readOnly || !property.name
    // A field that is in use keeps its place.
    if (!isFocused(this.field)) {
      const { length } = textOf(property)
      const wide = this.kind === 'list' || this.kind === 'yaml' || length > 28
      this.dom.dataset.wide = this.kind === 'lines' || length > 60 ? 'full' : String(wide)
    }
    this.sync()
  }

  focus() {
    this.control?.focus()
  }

  private use(control: HTMLElement) {
    this.control = control
    control.setAttribute('aria-label', this.property.name)
  }

  /** Shows a field for the name in the place of the name. */
  rename() {
    const { form, name } = this
    const input = document.createElement('input')
    input.className = 'md-property-rename'
    input.value = this.property.name
    input.setAttribute('aria-label', `New name of ${this.property.name}`)
    name.replaceWith(input)
    input.focus()
    input.select()
    const next = () => input.value.trim()
    const taken = () => next() !== this.property.name && form.has(next())
    const end = (save: boolean) => {
      const text = next()
      const write = save && text && text !== this.property.name && !taken()
      input.replaceWith(name)
      const { name: old } = this.property
      return write && form.write(renameProperty(form.view.state, this.property, text), this)
        ? text
        : old
    }
    input.addEventListener('input', () => input.setAttribute('aria-invalid', String(taken())))
    input.addEventListener('keydown', (event) => {
      if (event.isComposing || !/^(?:Enter|Tab|Escape)$/.test(event.key)) return
      event.preventDefault()
      event.stopPropagation()
      if (event.key === 'Escape' || !taken()) form.focusNamed(end(event.key !== 'Escape'))
    })
    onLeave(input, () => end(true))
  }

  setType(type: Type) {
    const { form } = this
    const changes = setType(form.view.state, this.property, type)
    if (!changes) return this.pickDate()
    this.outdated = true
    form.write(changes, this)
    form.focusNamed(this.property.name)
  }

  /** Asks for a day. The text stays until there is one. */
  private pickDate() {
    const { form } = this
    this.field.replaceChildren()
    const input = element(this.field, 'input', 'md-property-date-input')
    input.type = 'date'
    this.use(input)
    this.outdated = true
    const { name } = this.property
    input.addEventListener('change', () => {
      if (input.value < '1') return
      form.write(setType(form.view.state, this.property, 'date', input.value)!, this)
      form.focusNamed(name)
    })
    input.addEventListener('keydown', (event) => {
      if (event.key !== 'Escape') return
      event.preventDefault()
      event.stopPropagation()
      form.refresh()
      form.focusNamed(name)
    })
    onLeave(input, () => form.refresh())
    input.focus()
    openPicker(input)
  }

  private get content() {
    const { value } = this.property
    return 'text' in value ? value.text : ''
  }

  private text() {
    // Half of a text can need quotes that the whole doesn't, such as the space in `a b`.
    let quote = ''
    const { area, show } = textField(this.field, this.kind === 'lines', (text) => {
      const changes = setText(this.form.view.state, this.property, text, quote)
      return this.form.write(changes, this, 'input.type.property')
    })
    this.use(area)
    onLeave(area, () => this.form.refresh())
    this.sync = () => {
      area.readOnly = this.form.readOnly
      const { value } = this.property
      if (show(this.content)) quote = 'quote' in value ? value.quote : ''
    }
  }

  private input(kind: 'date' | 'checkbox') {
    const label = element(this.field, 'label', `md-property-${kind}`)
    const input = element(label, 'input')
    input.type = kind
    if (kind === 'checkbox') input.setAttribute('role', 'switch')
    const shown = element(label, 'span')
    this.use(input)
    const write = (text: string) =>
      this.form.write(setText(this.form.view.state, this.property, text), this)
    input.addEventListener('change', () => {
      if (kind === 'checkbox') write(String(input.checked))
      // A date being typed is empty at first, and then has a year such as 0002.
      else if (input.value > '1') write(input.value)
    })
    if (kind === 'date') input.addEventListener('click', () => openPicker(input))
    onLeave(input, () => {
      if (kind === 'date' && !input.value && !input.validity.badInput) write('')
      this.form.refresh()
    })
    this.sync = () => {
      input.disabled = this.form.readOnly
      if (kind === 'checkbox') {
        input.checked = this.content.toLowerCase() === 'true'
        shown.textContent = input.checked ? 'Yes' : 'No'
      } else {
        if (input.value !== this.content) input.value = this.content
        shown.textContent = showDate(this.content)
      }
    }
  }

  private list() {
    const { form } = this
    const items = element(this.field, 'span', 'md-property-items')
    const input = element(this.field, 'input', 'md-property-new-item')
    input.placeholder = 'Add…'
    this.use(input)
    input.setAttribute('aria-label', `Add to ${this.property.name}`)
    const add = () => {
      const text = input.value.trim()
      input.value = ''
      if (text && !form.write(addItem(form.view.state, this.property, text), this)) input.value = text
    }
    const remove = (index: number) => form.write(removeItem(this.property, index), this)
    input.addEventListener('keydown', (event) => {
      if (event.isComposing) return
      if (event.key === 'Enter' || event.key === ',') {
        event.preventDefault()
        event.stopPropagation()
        add()
      } else if (event.key === 'Backspace' && !input.value) {
        const { value } = this.property
        if (value.kind === 'list' && value.items.length) remove(value.items.length - 1)
      }
    })
    onLeave(input, add)
    this.sync = () => {
      const { value } = this.property
      input.hidden = form.readOnly
      items.replaceChildren()
      if (value.kind !== 'list') return
      value.items.forEach(({ text }, index) => {
        const item = element(items, 'span', 'md-property-item', text)
        if (form.readOnly) return
        button(item, '×', `Remove ${text}`, () => {
          remove(index)
          input.focus()
        })
      })
    }
  }

  private yaml() {
    const code = button(this.field, '', '', () => this.form.openText(this.property.from))
    this.use(code)
    code.setAttribute('aria-label', `${this.property.name || 'Property'}, edit as text`)
    this.sync = () => {
      const { value } = this.property
      const pairs = value.kind === 'yaml' && value.pairs
      code.className = pairs ? 'md-property-pairs' : 'md-property-yaml'
      code.textContent = pairs ? '' : this.content
      for (const [name, text] of pairs || []) {
        const pair = element(code, 'span')
        element(pair, 'span', 'md-property-key', name)
        pair.append(text)
      }
    }
  }
}

function openPicker(input: HTMLInputElement) {
  // Some browsers have no picker, or open it only after a press. The date can be typed too.
  try {
    input.showPicker()
  } catch {}
}

class Form {
  readonly dom = document.createElement('div')
  readOnly = false
  private rows: Row[] = []
  private readonly byName = new Map<string, Row>()
  private readonly list: HTMLElement
  private readonly naming: HTMLElement
  private readonly newName: HTMLInputElement
  private readonly add: HTMLButtonElement
  /** The row that was last in use. */
  private current?: Row

  constructor(readonly view: EditorView) {
    this.dom.className = 'md-properties'
    this.dom.setAttribute('role', 'group')
    this.dom.setAttribute('aria-label', 'Properties')
    this.list = element(this.dom, 'div', 'md-property-list')
    this.naming = element(this.list, 'div', 'md-property')
    this.naming.hidden = true
    element(this.naming, 'span', 'md-property-name', 'New property')
    this.newName = element(this.naming, 'input', 'md-property-new')
    this.newName.placeholder = 'Name'
    this.newName.setAttribute('aria-label', 'Name of the new property')
    const foot = element(this.list, 'div', 'md-properties-foot')
    this.add = button(foot, 'Add property', '', () => {
      this.naming.hidden = false
      this.newName.focus()
      view.requestMeasure()
    })
    this.add.className = 'md-icon-plus'
    button(foot, 'Edit as text', '', () => {
      const { state } = view
      const { property } = this.current ?? {}
      this.openText(property?.from ?? propertiesOf(state)[0]?.from ?? state.doc.line(2).from)
    })
    this.newName.addEventListener('keydown', (event) => {
      if (event.isComposing || !/^(?:Enter|Tab|Escape)$/.test(event.key)) return
      const name = this.newName.value.trim()
      if (event.key === 'Tab' && !name) return
      event.preventDefault()
      event.stopPropagation()
      if (event.key !== 'Escape' && name) this.addNamed(name)?.focus()
      else this.endNaming()
    })
    onLeave(this.newName, () => {
      const name = this.newName.value.trim()
      if (name) this.addNamed(name)
      else this.endNaming()
    })
    this.dom.addEventListener('focusin', ({ target }) => {
      const row = this.rows.find(({ dom }) => dom.contains(target as Node))
      if (row) this.current = row
      this.place(row)
    })
    this.dom.addEventListener('mousedown', (event) => this.mousedown(event))
    this.dom.addEventListener('keydown', (event) => this.keydown(event))
    drawnBlocks.set(this.dom, {
      enter: (forward) => (this.rows.at(forward ? 0 : -1) ?? this.add).focus(),
      resume: () => {
        const { head } = view.state.selection.main
        const row =
          this.rows.find(({ property: { from, to } }) => from <= head && head <= to) ??
          this.rows.at(-1)
        if (!row || !isFocused(row.dom)) (row ?? this.add).focus()
      },
    })
  }

  show({ properties, readOnly }: PropertiesWidget) {
    closeMenu(this.dom)
    this.readOnly = readOnly
    this.add.hidden = readOnly
    const seen = new Map<string, number>()
    const keys = properties.map(({ name }) => {
      const count = seen.get(name) ?? 0
      seen.set(name, count + 1)
      return `${count} ${name}`
    })
    // First, so that what is below them doesn't have to move. A field that moves loses the focus.
    for (const [key, { dom }] of this.byName) {
      if (keys.includes(key)) continue
      dom.remove()
      this.byName.delete(key)
    }
    this.rows = properties.map((property, index) => {
      const key = keys[index]
      let row = this.byName.get(key)
      if (row?.fits(property)) row.show(property)
      else {
        row?.dom.remove()
        row = new Row(this, key, property)
        this.byName.set(key, row)
      }
      const place = this.list.children[index]
      if (place !== row.dom) this.list.insertBefore(row.dom, place)
      return row
    })
    if (this.current && !this.rows.includes(this.current)) this.current = undefined
  }

  /** Gives each row the field for its value, after typing has changed what the value is. */
  refresh() {
    this.show(propertiesWidget(this.view.state))
  }

  /** Puts the note's caret after the name of a property, or where a new one goes. */
  private place(row?: Row) {
    const { state } = this.view
    const end = state.doc.lineAt(endOf(noteOf(state).frontmatter!)).from
    const anchor = row?.property.colon ?? end
    if (state.field(userPlace) === 'block' && state.selection.main.head === anchor) return
    this.view.dispatch({ selection: { anchor }, effects: inBlock.of(null) })
  }

  /** Changes a property. Undo comes back to it. Returns whether the note has changed. */
  write(changes: ChangeSpec, row?: Row, userEvent = 'input.property') {
    if (this.readOnly) return false
    this.place(row)
    const changed = dispatchEdit(this.view, {
      changes,
      annotations: [
        Transaction.userEvent.of(userEvent),
        ...(userEvent === 'input.property' ? [isolateHistory.of('full')] : []),
      ],
    })
    // The field already has what the note refused.
    if (!changed) row?.show(row.property)
    return changed
  }

  openText(anchor: number) {
    this.view.dispatch({ selection: { anchor }, scrollIntoView: true, userEvent: 'select' })
    this.view.focus()
  }

  has(name: string) {
    return this.byName.has(`0 ${name}`)
  }

  focusNamed(name: string) {
    this.byName.get(`0 ${name}`)?.focus()
  }

  openMenu({ key }: Row, byKey: boolean) {
    const { view } = this
    const open = () => {
      const row = this.byName.get(key)
      if (!row) return
      const type = typeOf(row.property)
      const groups: MenuGroup[] = [{ items: [{ text: 'Rename', run: () => row.rename() }] }]
      if (type)
        groups.push({
          title: 'Type',
          items: TYPES.map(([to, text]) => ({
            text,
            checked: to === type,
            run: () => (to === type ? row.focus() : row.setType(to)),
          })),
        })
      else {
        const run = () => this.openText(row.property.from)
        groups.push({ items: [{ text: 'Edit as text', run }] })
      }
      groups.push({ items: [{ text: 'Remove', danger: true, run: () => this.remove(row) }] })
      openMenu(view, this.dom, row.name, groups, { byKey, back: row.name })
    }
    const { activeElement } = this.dom.getRootNode() as Document | ShadowRoot
    // Leaving a field can change it, and closes a menu.
    if (this.dom.contains(activeElement) && !isMenuOpen(this.dom))
      (activeElement as HTMLElement).blur()
    queueMicrotask(open)
  }

  private remove(row: Row) {
    const index = this.rows.indexOf(row)
    this.write(removeProperty(row.property), row)
    const next = this.rows[Math.min(index, this.rows.length - 1)]
    if (next) next.focus()
    else this.add.focus()
  }

  private endNaming() {
    const focused = isFocused(this.newName)
    this.newName.value = ''
    this.naming.hidden = true
    if (focused) this.add.focus()
    this.view.requestMeasure()
  }

  /** Adds a property, or finds the one that has the name. */
  private addNamed(name: string) {
    if (!this.has(name) && !this.write(addProperty(this.view.state, name))) return
    // Broken YAML above it can take the new line for something else.
    const row = this.byName.get(`0 ${name}`)
    this.newName.value = ''
    if (isFocused(this.newName)) row?.focus()
    this.endNaming()
    return row
  }

  // A press beside a field goes to the field, and one on nothing leaves the focus where it is.
  private mousedown(event: MouseEvent) {
    const target = event.target as HTMLElement
    if (event.button !== 0 || target.closest('input, textarea, button, label, .md-menu')) return
    event.preventDefault()
    const row = this.rows.find(({ dom }) => dom.contains(target))
    row?.focus()
  }

  private keydown(event: KeyboardEvent) {
    const { view } = this
    const { key } = event
    if (event.isComposing) return
    if (noteKeys(view, event)) return
    const out = (forward: boolean) => leave(view, this.dom, forward)
    const index = this.rows.findIndex(({ dom }) => dom.contains(event.target as Node))
    let done = false
    if (key === 'Escape') {
      done = true
      if (!out(true)) this.openText(view.state.selection.main.head)
    } else if (index >= 0 && isMenuKey(event)) {
      done = true
      this.openMenu(this.rows[index], true)
    } else if (index < 0 || event.altKey || event.metaKey || event.ctrlKey || event.shiftKey) return
    else if (
      key === 'Enter' &&
      this.rows[index].kind === 'text' &&
      event.target instanceof HTMLTextAreaElement
    ) {
      done = true
      this.rows[index + 1]?.focus()
    }
    else if (/^Arrow(?:Up|Down)$/.test(key) && atEdge(event.target as Element, key)) {
      const next = this.rows[index + (key === 'ArrowDown' ? 1 : -1)]
      done = true
      if (next) next.focus()
      else done = out(key === 'ArrowDown')
    }
    if (done) event.preventDefault()
  }
}
