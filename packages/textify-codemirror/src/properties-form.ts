import { isolateHistory } from '@codemirror/commands'
import { type ChangeSpec, type EditorState, Transaction } from '@codemirror/state'
import { type EditorView, WidgetType } from '@codemirror/view'
import {
  actionLine,
  atEdge,
  button,
  element,
  entrances,
  hasRoom,
  isFocused,
  isToolbarKey,
  leave,
  noteKeys,
  onLeave,
  textField,
} from './fields'
import {
  addItem,
  addProperty,
  propertiesOf,
  type Property,
  removeItem,
  removeProperty,
  setText,
} from './properties'
import { endOf, noteOf } from './syntax'

const forms = new WeakMap<HTMLElement, Form>()

/** The frontmatter as fields. Its text is the only copy: a field writes to it as you type. */
class PropertiesWidget extends WidgetType {
  constructor(
    readonly source: string,
    readonly properties: readonly Property[],
    readonly readOnly: boolean,
    readonly room: boolean,
  ) {
    super()
  }
  eq(other: PropertiesWidget) {
    return (
      this.source === other.source && this.readOnly === other.readOnly && this.room === other.room
    )
  }
  get estimatedHeight() {
    return this.properties.length * 32 + 80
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
  return new PropertiesWidget(source, propertiesOf(state), state.readOnly, hasRoom(state, end))
}

let ids = 0

class Row {
  readonly dom = document.createElement('div')
  readonly kind: Property['value']['kind']
  private readonly label: HTMLLabelElement
  private readonly field: HTMLElement
  private sync: () => void = () => {}

  constructor(
    readonly form: Form,
    public property: Property,
  ) {
    this.kind = property.value.kind
    this.dom.className = 'md-property'
    this.label = element(this.dom, 'label', 'md-property-name', property.name)
    this.field = element(this.dom, 'div', 'md-property-value')
    if (this.kind === 'yaml') this.yaml()
    else if (this.kind === 'list') this.list()
    else if (this.kind === 'text' || this.kind === 'lines') this.text()
    else this.input(this.kind)
    this.show(property)
  }

  /** Whether the row can show this value. A field that is in use stays as it is. */
  fits({ value: { kind } }: Property) {
    if (kind === this.kind) return true
    const single = /^(?:text|date|checkbox)$/
    return single.test(kind) && single.test(this.kind) && isFocused(this.field)
  }

  show(property: Property) {
    this.property = property
    this.sync()
  }

  focus() {
    this.label.control?.focus()
  }

  private name(control: HTMLElement) {
    control.id = `tx-property-${++ids}`
    this.label.htmlFor = control.id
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
      this.form.write(changes, 'input.type.property')
    })
    this.name(area)
    onLeave(area, () => this.form.refresh())
    this.sync = () => {
      area.readOnly = this.form.readOnly
      const { value } = this.property
      if (show(this.content)) quote = 'quote' in value ? value.quote : ''
    }
  }

  private input(kind: 'date' | 'checkbox') {
    const input = element(this.field, 'input', `md-property-${kind}`)
    input.type = kind
    this.name(input)
    const write = (text: string) =>
      this.form.write(setText(this.form.view.state, this.property, text))
    input.addEventListener('change', () => {
      if (kind === 'checkbox') write(String(input.checked))
      // A date being typed is empty at first, and then has a year such as 0002.
      else if (input.value > '1') write(input.value)
    })
    onLeave(input, () => {
      if (kind === 'date' && !input.value && !input.validity.badInput) write('')
      this.form.refresh()
    })
    this.sync = () => {
      input.disabled = this.form.readOnly
      if (kind === 'checkbox') input.checked = this.content.toLowerCase() === 'true'
      else if (input.value !== this.content) input.value = this.content
    }
  }

  private list() {
    const { form } = this
    const items = element(this.field, 'span', 'md-property-items')
    const input = element(this.field, 'input', 'md-property-new-item')
    input.placeholder = 'add'
    this.name(input)
    const add = () => {
      const text = input.value.trim()
      input.value = ''
      if (text) form.write(addItem(form.view.state, this.property, text))
    }
    const remove = (index: number) => form.write(removeItem(this.property, index))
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
    const code = button(this.field, '', 'Edit as text', () => {
      this.form.openText(this.property.from)
    })
    code.className = 'md-property-yaml'
    code.removeAttribute('aria-label')
    this.name(code)
    this.sync = () => {
      code.textContent = this.content
    }
  }
}

class Form {
  readonly dom = document.createElement('div')
  readOnly = false
  private rows: Row[] = []
  private readonly byName = new Map<string, Row>()
  private readonly list: HTMLElement
  private readonly newName: HTMLInputElement
  private readonly edits: HTMLElement
  private readonly add: HTMLButtonElement
  private readonly remove: HTMLButtonElement
  private readonly enterActions: () => void
  /** The row that the actions are for. */
  private current?: Row

  constructor(readonly view: EditorView) {
    this.dom.className = 'md-properties'
    this.dom.setAttribute('role', 'group')
    this.dom.setAttribute('aria-label', 'Properties')
    this.list = element(this.dom, 'div', 'md-property-list')
    this.newName = element(this.list, 'input', 'md-property-new')
    this.newName.placeholder = 'name'
    this.newName.setAttribute('aria-label', 'Name of the new property')
    this.newName.hidden = true
    const { line, group, enter } = actionLine(this.dom, 'Properties')
    this.enterActions = enter
    this.edits = group('Property')
    this.add = button(this.edits, '+', 'Add property', () => {
      this.newName.hidden = false
      this.newName.focus()
      view.requestMeasure()
    })
    this.remove = button(this.edits, '×', 'Remove property', () => this.removeCurrent())
    button(line, 'Edit as text', '', () => {
      const { state } = view
      const { property } = this.current ?? {}
      this.openText(property?.from ?? propertiesOf(state)[0]?.from ?? state.doc.line(2).from)
    }).className = 'md-action-text'
    this.newName.addEventListener('keydown', (event) => {
      if (event.isComposing || !/^(?:Enter|Tab|Escape)$/.test(event.key)) return
      const name = this.newName.value.trim()
      if (event.key === 'Tab' && !name) return
      event.preventDefault()
      event.stopPropagation()
      if (event.key !== 'Escape' && name) this.addNamed(name).focus()
      else this.endNaming()
    })
    onLeave(this.newName, () => {
      const name = this.newName.value.trim()
      if (name) this.addNamed(name)
      else this.endNaming()
    })
    this.dom.addEventListener('focusin', ({ target }) => {
      const row = this.rows.find(({ dom }) => dom.contains(target as Node))
      if (row) this.setCurrent(row)
    })
    this.dom.addEventListener('mousedown', (event) => this.mousedown(event))
    this.dom.addEventListener('keydown', (event) => this.keydown(event))
    entrances.set(this.dom, (forward) => {
      const row = this.rows.at(forward ? 0 : -1)
      if (row) row.focus()
      else this.add.focus()
    })
  }

  show({ properties, readOnly, room }: PropertiesWidget) {
    this.dom.classList.toggle('md-room', room)
    this.readOnly = readOnly
    this.edits.hidden = readOnly
    this.dom.classList.toggle('md-properties-empty', !properties.length)
    const seen = new Map<string, number>()
    const left = new Set(this.byName.keys())
    this.rows = properties.map((property, index) => {
      const count = seen.get(property.name) ?? 0
      seen.set(property.name, count + 1)
      const key = `${count} ${property.name}`
      let row = this.byName.get(key)
      if (row?.fits(property)) row.show(property)
      else {
        row?.dom.remove()
        row = new Row(this, property)
        this.byName.set(key, row)
      }
      left.delete(key)
      // A field loses the focus when it moves, so only a row in the wrong place does.
      const place = this.list.children[index]
      if (place !== row.dom) this.list.insertBefore(row.dom, place)
      return row
    })
    for (const key of left) {
      this.byName.get(key)!.dom.remove()
      this.byName.delete(key)
    }
    if (this.current && !this.rows.includes(this.current)) this.setCurrent(undefined)
  }

  /** Gives each row the field for its value, after typing has changed what the value is. */
  refresh() {
    this.show(propertiesWidget(this.view.state))
  }

  write(changes: ChangeSpec, userEvent = 'input.property') {
    if (this.readOnly) return
    this.view.dispatch({
      changes,
      annotations: [
        Transaction.userEvent.of(userEvent),
        ...(userEvent === 'input.property' ? [isolateHistory.of('full')] : []),
      ],
    })
  }

  openText(anchor: number) {
    this.view.dispatch({ selection: { anchor }, scrollIntoView: true, userEvent: 'select' })
    this.view.focus()
  }

  private setCurrent(row: Row | undefined) {
    this.current?.dom.classList.remove('md-active')
    this.current = row
    row?.dom.classList.add('md-active')
    this.remove.disabled = !row?.property.name
  }

  private removeCurrent() {
    const { current, rows } = this
    if (!current) return
    const index = rows.indexOf(current)
    this.write(removeProperty(current.property))
    const next = this.rows[Math.min(index, this.rows.length - 1)]
    if (next) next.focus()
    else this.add.focus()
  }

  private endNaming() {
    const focused = isFocused(this.newName)
    this.newName.value = ''
    this.newName.hidden = true
    if (focused) this.add.focus()
    this.view.requestMeasure()
  }

  /** Adds a property, or finds the one that has the name. */
  private addNamed(name: string) {
    if (!this.byName.has(`0 ${name}`)) this.write(addProperty(this.view.state, name))
    const row = this.byName.get(`0 ${name}`)!
    this.newName.value = ''
    if (isFocused(this.newName)) row.focus()
    this.endNaming()
    return row
  }

  // A press beside a field goes to the field, and one on nothing leaves the focus where it is.
  private mousedown(event: MouseEvent) {
    const target = event.target as HTMLElement
    if (event.button !== 0 || target.closest('input, textarea, button, label')) return
    event.preventDefault()
    const row = this.rows.find(({ dom }) => dom.contains(target))
    row?.focus()
  }

  private keydown(event: KeyboardEvent) {
    const { view } = this
    const { key } = event
    if (event.isComposing) return
    if (noteKeys(view, event)) {
      // Undoing can take the field away, or show the text instead of the form.
      if (!this.dom.isConnected) view.focus()
      else if (!isFocused(this.dom)) (this.rows.at(-1) ?? this.add).focus()
      return
    }
    const out = (forward: boolean) => {
      const { frontmatter } = noteOf(view.state)
      return leave(view, { from: frontmatter!.from, to: endOf(frontmatter!) }, forward)
    }
    const index = this.rows.findIndex(({ dom }) => dom.contains(event.target as Node))
    let done = false
    if (key === 'Escape') {
      done = true
      if (!out(true)) view.focus()
    } else if (isToolbarKey(event)) {
      done = true
      this.enterActions()
    } else if (index < 0 || event.altKey || event.metaKey || event.ctrlKey || event.shiftKey) return
    else if (key === 'Enter' && this.rows[index].kind === 'text') done = true
    else if (/^Arrow(?:Up|Down)$/.test(key) && atEdge(event.target as Element, key)) {
      const next = this.rows[index + (key === 'ArrowDown' ? 1 : -1)]
      done = true
      if (next) next.focus()
      else done = out(key === 'ArrowDown')
    }
    if (done) event.preventDefault()
  }
}
