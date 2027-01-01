import { defaultKeymap, history, historyKeymap } from '@codemirror/commands'
import { Compartment, EditorState, type Extension } from '@codemirror/state'
import type { EditorOptions } from '@mempipe/textify'
import { drawSelection, EditorView, keymap, scrollPastEnd } from '@codemirror/view'
import { userPlace } from './caret'
import {
  hiddenLineKeys,
  keepBlocks,
  lineHider,
  refreshEffect,
  uncoverCaret,
} from './hidden-lines'
import type { MarkdownHost } from './host'
import { altCursor, preview } from './preview'
import { pointerAnchor } from './scroll'
import { markdownSyntax } from './syntax'
import { activeCell, caretBack, redoPlace, undoPlace } from './table'
import { typing } from './typing'

export type EditorMode = 'live' | 'source'

export interface MarkdownEditorOptions {
  host?: MarkdownHost
  /** `live` formats the note, and `source` shows its Markdown. */
  mode?: EditorMode
  /** Lets the last line scroll to the top. Turn it off in an editor that is as high as its text. */
  scrollPastEnd?: boolean
  /** The editor's own undo. Turn it off when people share the text, and add an undo that knows. */
  history?: boolean
  /**
   * The mentions that take a value, as `@due(Friday)`. Each name is its parts:
   * `[['due'], ['schedule', 'due date']]`.
   */
  mentionExtensions?: EditorOptions['mentionExtensions']
}

/**
 * A Markdown editor, as extensions for your own `EditorView`. `module` is the compiled `editor.wasm`
 * of `@mempipe/textify`.
 */
export function markdownEditor(
  module: WebAssembly.Module,
  {
    host = {},
    mode = 'live',
    scrollPastEnd: pastEnd = true,
    history: ownHistory = true,
    mentionExtensions,
  }: MarkdownEditorOptions = {},
) {
  const modes = new Compartment()
  const live = [
    preview(host),
    altCursor,
    undoPlace,
    lineHider(host),
    hiddenLineKeys,
    keepBlocks,
    uncoverCaret,
    pointerAnchor,
    EditorView.editorAttributes.of({ class: 'live-preview' }),
  ]
  const extensions: Extension = [
    markdownSyntax(module, { mentionExtensions }),
    typing,
    // Plain Markdown has them too, for an undo there of a change in a cell.
    userPlace,
    activeCell,
    redoPlace,
    caretBack,
    ownHistory ? [history(), keymap.of(historyKeymap)] : [],
    keymap.of(defaultKeymap),
    drawSelection(),
    EditorState.allowMultipleSelections.of(true),
    EditorView.lineWrapping,
    pastEnd ? scrollPastEnd() : [],
    modes.of(mode === 'live' ? live : []),
    EditorView.editorAttributes.of({ class: 'tx-markdown-editor' }),
  ]
  return {
    extensions,
    /** Keeps the text, the selection, the undo history and the line at the top. */
    setMode(view: EditorView, next: EditorMode) {
      const { left, top, height } = view.scrollDOM.getBoundingClientRect()
      const anchor =
        height && view.scrollDOM.scrollTop !== 0
          ? view.posAtCoords({ x: left + 1, y: top + 1 }, false)
          : null
      const coords = anchor === null ? null : view.coordsAtPos(anchor)
      // scrollSnapshot can pick another line when the height of the text changes with the mode.
      const scroll =
        anchor !== null && coords
          ? EditorView.scrollIntoView(anchor, { y: 'start', yMargin: coords.top - top })
          : view.scrollSnapshot()
      view.dispatch({ effects: [modes.reconfigure(next === 'live' ? live : []), scroll] })
    },
    /** Asks the host again, after an answer of its has changed. */
    refresh(view: EditorView) {
      view.dispatch({ effects: refreshEffect.of(null) })
    },
  }
}
