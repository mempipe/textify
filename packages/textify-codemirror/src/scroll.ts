import { type EditorView, ViewPlugin, type ViewUpdate } from '@codemirror/view'

/**
 * Keeps what was pressed where it was on the screen, by scrolling as far as it moved. A press can
 * change the height of what is above it. A new line starts with an estimated height, so this corrects
 * itself after the line is measured. CodeMirror's own scrollIntoView would also scroll the page.
 */
export function holdStill(view: EditorView, top: number, measure: () => number | undefined) {
  const hold = (passes: number) =>
    view.requestMeasure({
      read: measure,
      write: (now) => {
        const drift = now === undefined ? 0 : now - top
        if (Math.abs(drift) < 1) return
        view.scrollDOM.scrollTop += drift
        if (passes > 1) hold(passes - 1)
      },
    })
  // In the same frame, CodeMirror's scroll anchoring would undo it.
  requestAnimationFrame(() => hold(3))
}

/** Keeps a clicked line where it was on the screen. */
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
      holdStill(view, clicked.top, () => view.coordsAtPos(clicked.pos)?.top)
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
