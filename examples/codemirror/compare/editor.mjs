// Times the same typing in CodeMirror with Textify, with Lezer and without syntax.
import {history} from '@codemirror/commands'
import {defaultHighlightStyle, defineLanguageFacet, Language, syntaxHighlighting} from '@codemirror/language'
import {EditorState} from '@codemirror/state'
import {EditorView, lineNumbers} from '@codemirror/view'
import wasm from '@mempipe/textify/editor.wasm?url'
import {markdown} from '../markdown.mjs'
import {cases, steps} from './notes.mjs'
import {parser} from './parser.mjs'

const module = await WebAssembly.compileStreaming(fetch(wasm))
const modes = {
  none: () => [],
  textify: () => markdown(module),
  lezer: () => [new Language(defineLanguageFacet(), parser, [], 'markdown'), syntaxHighlighting(defaultHighlightStyle)],
}
const frame = () => new Promise(done => requestAnimationFrame(() => setTimeout(done)))
const at = (list, part) => list.toSorted((a, b) => a - b)[Math.floor(list.length * part)]

window.run = async (count = 200) => {
  const rows = []
  for (const [name, plan] of Object.entries(cases)) {
    for (const [mode, extension] of Object.entries(modes)) {
      const state = EditorState.create({doc: plan.text, extensions: [lineNumbers(), history(), EditorView.lineWrapping, extension()]})
      const view = new EditorView({state, parent: document.querySelector('#editor')})
      view.dispatch({effects: EditorView.scrollIntoView(plan.at ?? 0, {y: 'center'})})
      for (let i = 0; i < 40; i++) await frame()
      const key = [], shown = []
      for (const {from, to, insert} of steps(plan, count)) {
        const start = performance.now()
        view.dispatch({changes: {from, to, insert}, userEvent: 'input.type'})
        key.push(performance.now() - start)
        await frame()
        shown.push(performance.now() - start)
      }
      rows.push({name, mode, key: at(key.slice(10), 0.5), slow: at(key.slice(10), 0.95), worst: Math.max(...key.slice(10)), keys: key.length})
      view.destroy()
      document.querySelector('#out').textContent = JSON.stringify(rows.at(-1))
    }
  }
  window.rows = rows
  document.querySelector('#out').textContent = 'Done\n' + rows.map(r => [r.name, r.mode, r.key.toFixed(2), r.slow.toFixed(2), r.worst.toFixed(2)].join(' | ')).join('\n')
  return rows
}
