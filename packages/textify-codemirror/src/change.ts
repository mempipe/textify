import type { ChangeSpec, EditorState } from '@codemirror/state'

/** Changes only what differs, so that people can type in one place together. */
export function replace(state: EditorState, from: number, to: number, insert: string): ChangeSpec {
  const old = state.sliceDoc(from, to)
  const most = Math.min(old.length, insert.length)
  let start = 0
  while (start < most && old[start] === insert[start]) start++
  if (/[\uD800-\uDBFF]/.test(old[start - 1])) start--
  let end = 0
  while (end < most - start && old.at(-1 - end) === insert.at(-1 - end)) end++
  if (/[\uDC00-\uDFFF]/.test(old.at(-end)!) && end) end--
  return { from: from + start, to: to - end, insert: insert.slice(start, insert.length - end) }
}
