import { isolateHistory } from '@codemirror/commands'
import { type ChangeSpec, type EditorState, Transaction } from '@codemirror/state'
import { type EditorView, runScopeHandlers, WidgetType } from '@codemirror/view'
import {
  addItem,
  addProperty,
  propertiesOf,
  type Property,
  removeItem,
  removeProperty,
  setText,
} from './properties'
import { noteOf } from './syntax'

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
  const { from, to } = noteOf(state).frontmatter!
  return new PropertiesWidget(state.sliceDoc(from, to), propertiesOf(state), state.readOnly)
}

function element<K extends keyof HTMLElementTagNameMap>(
  parent: HTMLElement,
  tag: K,
  className: string,
  text = '',
) {
  const node = parent.appendChild(document.createElement(tag))
  node.className = className
  node.textContent = text
  return node
}

function button(parent: HTMLElement, className: string, text: string, press: () => void) {
  const node = element(parent, 'button', className, text)
  node.type = 'button'
  node.addEventListener('click', press)
  return node
}

const isFocused = (node: HTMLElement) =>
  node.contains((node.getRootNode() as Document | ShadowRoot).activeElement)

/** Runs after the focus has left a node that is still in the page. */
function onLeave(node: HTMLElement, leave: () => void) {
  // CodeMirror can be the one that removes the node, and takes no edit until it is done.
  node.addEventListener('focusout', () =>
    queueMicrotask(() => {
      if (node.isConnected && !isFocused(node)) leave()
    }),
  )
}

let ids = 0

class Row {
  readonly dom = document.createElement('div')
  readonly kind: Property['value']['kind']
  private readonly label: HTMLLabelElement
  private readonly field: HTMLElement
  private readonly remove: HTMLButtonElement
  private sync: () => void = () => {}

  constructor(
    readonly form: Form,
    public property: Property,
  ) {
    this.kind = property.value.kind
    this.dom.className = 'md-property'
    this.label = element(this.dom, 'label', 'md-property-name', property.name)
    this.field = element(this.dom, 'div', 'md-property-value')
    this.remove = button(this.dom, 'md-property-remove', '✕', () => {
      form.write(removeProperty(this.property))
      form.add.focus()
    })
    this.remove.setAttribute('aria-label', `Remove ${property.name}`)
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
    this.remove.hidden = this.form.readOnly || !property.name
    this.sync()
  }

  focus() {
    this.label.control?.focus()
  }

  private name(control: HTMLElement) {
    control.id = `tx-property-${++ids}`
    this.label.htmlFor = control.id
  }

  private get value() {
    const { value } = this.property
    return 'text' in value ? value.text : ''
  }

  private text() {
    // The box behind the text area has the same text, and gives it its height.
    const grow = element(this.field, 'div', 'md-property-text')
    const area = element(grow, 'textarea', '')
    area.rows = 1
    this.name(area)
    const set = (text: string) => {
      if (area.value !== text) area.value = text
      grow.dataset.text = text
    }
    let writing = false
    // Half of a text can need quotes that the whole doesn't, such as the space in `a b`.
    let quote = ''
    area.addEventListener('input', () => {
      const text = this.kind === 'lines' ? area.value : area.value.replace(/\s*\n\s*/g, ' ')
      set(text)
      writing = true
      const changes = setText(this.form.view.state, this.property, text, quote)
      this.form.write(changes, 'input.type.property')
      writing = false
    })
    area.addEventListener('keydown', (event) => {
      if (event.key === 'Enter' && this.kind === 'text' && !event.isComposing) event.preventDefault()
    })
    onLeave(area, () => this.form.refresh())
    this.sync = () => {
      area.readOnly = this.form.readOnly
      if (writing) return
      const { value } = this.property
      quote = 'quote' in value ? value.quote : ''
      set(this.value)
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
      if (kind === 'checkbox') input.checked = this.value.toLowerCase() === 'true'
      else if (input.value !== this.value) input.value = this.value
    }
  }

  private list() {
    const { form } = this
    const chips = element(this.field, 'span', 'md-property-items')
    const input = element(this.field, 'input', 'md-property-new-item')
    input.placeholder = 'Add…'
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
      chips.replaceChildren()
      if (value.kind !== 'list') return
      value.items.forEach(({ text }, index) => {
        const chip = element(chips, 'span', 'md-property-item', text)
        if (form.readOnly) return
        const press = () => {
          remove(index)
          input.focus()
        }
        button(chip, '', '✕', press).setAttribute('aria-label', `Remove ${text}`)
      })
    }
  }

  private yaml() {
    const code = button(this.field, 'md-property-yaml', '', () => {
      this.form.openText(this.property.from)
    })
    code.title = 'Edit as text'
    this.name(code)
    this.sync = () => {
      code.textContent = this.value
    }
  }
}

class Form {
  readonly dom = document.createElement('div')
  readOnly = false
  private readonly rows = new Map<string, Row>()
  private readonly list: HTMLElement
  readonly add: HTMLButtonElement
  private readonly newName: HTMLInputElement

  constructor(readonly view: EditorView) {
    this.dom.className = 'md-properties'
    this.dom.setAttribute('role', 'group')
    this.dom.setAttribute('aria-label', 'Properties')
    const header = element(this.dom, 'div', 'md-properties-header')
    element(header, 'span', 'md-properties-title', 'Properties')
    button(header, 'md-properties-button', 'Edit as text', () => {
      const { state } = view
      this.openText(propertiesOf(state)[0]?.from ?? state.doc.line(2).from)
    })
    this.list = element(this.dom, 'div', '')
    const footer = element(this.dom, 'div', '')
    this.add = button(footer, 'md-properties-button', '+ Add property', () => this.naming(true))
    this.newName = element(footer, 'input', 'md-property-new')
    this.newName.placeholder = 'Name'
    this.newName.setAttribute('aria-label', 'Name of the new property')
    this.newName.hidden = true
    this.newName.addEventListener('keydown', (event) => {
      if (event.isComposing || !/^(?:Enter|Tab|Escape)$/.test(event.key)) return
      if (event.key === 'Tab' && !this.newName.value.trim()) return
      event.preventDefault()
      event.stopPropagation()
      const name = event.key === 'Escape' ? '' : this.newName.value.trim()
      if (name) this.addNamed(name)?.focus()
      else this.naming(false)
    })
    onLeave(this.newName, () => {
      const name = this.newName.value.trim()
      if (name) this.addNamed(name)
      else this.naming(false)
    })
    this.dom.addEventListener('keydown', (event) => this.keydown(event))
  }

  show({ properties, readOnly }: PropertiesWidget) {
    this.readOnly = readOnly
    this.add.parentElement!.hidden = readOnly
    const seen = new Map<string, number>()
    const left = new Set(this.rows.keys())
    properties.forEach((property, index) => {
      const count = seen.get(property.name) ?? 0
      seen.set(property.name, count + 1)
      const key = `${count} ${property.name}`
      let row = this.rows.get(key)
      if (row?.fits(property)) row.show(property)
      else {
        row?.dom.remove()
        row = new Row(this, property)
        this.rows.set(key, row)
      }
      left.delete(key)
      // A field loses the focus when it moves, so only a row in the wrong place does.
      const place = this.list.children[index]
      if (place !== row.dom) this.list.insertBefore(row.dom, place ?? null)
    })
    for (const key of left) {
      this.rows.get(key)!.dom.remove()
      this.rows.delete(key)
    }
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

  private naming(on: boolean) {
    const focused = isFocused(this.newName)
    this.newName.value = ''
    this.newName.hidden = !on
    this.add.hidden = on
    if (on) this.newName.focus()
    else if (focused) this.add.focus()
    this.view.requestMeasure()
  }

  /** Adds a property, or finds the one that has the name. */
  private addNamed(name: string) {
    if (!this.rows.has(`0 ${name}`)) this.write(addProperty(this.view.state, name))
    this.naming(false)
    return this.rows.get(`0 ${name}`)
  }

  private keydown(event: KeyboardEvent) {
    const { view } = this
    if (event.key === 'Escape') {
      event.preventDefault()
      view.focus()
    } else if ((event.metaKey || event.ctrlKey) && /^[zys]$/i.test(event.key)) {
      // The note's own undo knows what was typed here, and the application may save with a key.
      if (runScopeHandlers(view, event, 'editor')) event.preventDefault()
      // Undoing can take the field away, or show the text instead of the form.
      if (!(event.target as Node).isConnected) (this.dom.isConnected ? this.add : view).focus()
    }
  }
}
