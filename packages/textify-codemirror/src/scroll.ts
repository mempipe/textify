import { type EditorView, ViewPlugin, type ViewUpdate } from '@codemirror/view'

/**
 * Scrolls the editor by how far `measure` says the line at `pos` moved. A new line starts with an
 * estimated height, so this corrects itself after the line is measured. CodeMirror's own
 * scrollIntoView would also scroll the page.
 */
export function holdPosition(
  view: EditorView,
  pos: number,
  measure: (coords: { top: number; bottom: number }) => number,
  passes = 3,
) {
  view.requestMeasure({
    read: () => view.coordsAtPos(pos),
    write: (coords) => {
      const drift = coords ? measure(coords) : 0
      if (Math.abs(drift) < 1) return
      view.scrollDOM.scrollTop += drift
      if (passes > 1) holdPosition(view, pos, measure, passes - 1)
    },
  })
}

/**
 * Keeps a clicked line where it was on the screen. The click can change the height of what is above
 * it, such as a table that the caret leaves. This waits a frame, because in the same one
 * CodeMirror's scroll anchoring would undo it.
 */
export const pointerAnchor = ViewPlugin.fromClass(
  class {
    clicked: { pos: number; top: number } | null = null
    // A press that moves no caret would leave its line here for a later one. A press on a drawn
    // table never reaches eventHandlers, so this listens before them.
    forget = () => {
      this.clicked = null
    }
    constructor(readonly view: EditorView) {
      view.contentDOM.addEventListener('mousedown', this.forget, true)
    }
    destroy() {
      this.view.contentDOM.removeEventListener('mousedown', this.forget, true)
    }
    update(update: ViewUpdate) {
      const clicked = this.clicked
      if (!clicked || !update.selectionSet) return
      this.clicked = null
      if (!update.transactions.some((tr) => tr.isUserEvent('select.pointer'))) return
      const view = update.view
      requestAnimationFrame(() =>
        holdPosition(view, clicked.pos, (coords) => coords.top - clicked.top),
      )
    }
  },
  {
    eventHandlers: {
      mousedown(event, view) {
        if (event.button !== 0) return
        const pos = view.posAtCoords({ x: event.clientX, y: event.clientY })
        const coords = pos === null ? null : view.coordsAtPos(pos)
        if (pos !== null && coords) this.clicked = { pos, top: coords.top }
      },
    },
  },
)
