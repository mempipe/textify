import { readFileSync } from 'node:fs'
import { EditorState } from '@codemirror/state'
import { EditorView } from '@codemirror/view'
import { markdownEditor, type MarkdownHost, type TableMode } from '../src/index'

const wasm = `${import.meta.dirname}/../../textify-wasm/dist/editor.wasm`
export const module = new WebAssembly.Module(readFileSync(wasm))

/** An editor in the page, as an application builds one. */
export function createEditor(
  parent: HTMLElement,
  doc: string,
  onUpdate?: (view: EditorView) => void,
  host?: MarkdownHost,
) {
  const editor = markdownEditor(module, { host })
  const view = new EditorView({
    parent,
    state: EditorState.create({
      doc,
      extensions: [
        editor.extensions,
        EditorView.updateListener.of((update) => onUpdate?.(update.view)),
      ],
    }),
  })
  return {
    view,
    setMode: (live: boolean) => editor.setMode(view, live ? 'live' : 'source'),
    setTableMode: (next: TableMode) => editor.setTableMode(view, next),
    refresh: () => editor.refresh(view),
  }
}
