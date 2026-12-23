import {defaultKeymap, history, historyKeymap} from '@codemirror/commands'
import {EditorView, keymap, lineNumbers} from '@codemirror/view'
import wasm from '@mempipe/textify/editor.wasm?url'
import {textify} from './textify.mjs'

const doc = `---
title: Launch plan
---
gantt
  dateFormat YYYY-MM-DD
  section Build
  Design :done, a1, 2026-12-01, 3d
  Review :a2, after a1,
  weekday funday
%% The two errors above are part of the example.
`

const module = await WebAssembly.compileStreaming(fetch(wasm))
new EditorView({
  doc,
  extensions: [
    lineNumbers(),
    history(),
    keymap.of([...defaultKeymap, ...historyKeymap]),
    textify(module, 'mermaid'),
  ],
  parent: document.body,
})
