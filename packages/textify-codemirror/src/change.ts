import { type ChangeSpec, type EditorState, Text, type TransactionSpec } from '@codemirror/state'
import type { EditorView } from '@codemirror/view'

/**
 * A text to insert. An application can have another line separator, such as `\r\n`, and CodeMirror
 * then takes `\n` in a string for a letter.
 */
export const lines = (text: string) => Text.of(text.split('\n'))

/** Changes the note. Returns whether it did, because an application can refuse a change. */
export function dispatchEdit(view: EditorView, spec: TransactionSpec) {
  const { doc } = view.state
  view.dispatch(spec)
  return view.state.doc !== doc
}

/** The part of a text that another text has differently. */
export function difference(old: string, text: string) {
  const most = Math.min(old.length, text.length)
  let start = 0
  while (start < most && old[start] === text[start]) start++
  if (/[\uD800-\uDBFF]/.test(old[start - 1])) start--
  let end = 0
  while (end < most - start && old.at(-1 - end) === text.at(-1 - end)) end++
  if (/[\uDC00-\uDFFF]/.test(old.at(-end)!) && end) end--
  return { from: start, to: old.length - end, insert: text.slice(start, text.length - end) }
}

/** Changes only what differs, so that people can type in one place together. */
export function replace({ doc }: EditorState, from: number, to: number, text: string): ChangeSpec {
  const change = difference(doc.sliceString(from, to), text)
  return { from: from + change.from, to: from + change.to, insert: lines(change.insert) }
}
