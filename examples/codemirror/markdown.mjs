// Shows Markdown from Textify in CodeMirror, without a Lezer tree. Each editor
// state holds its own version of the document, so undo and a state that is
// never shown need nothing more.
import {StateField} from '@codemirror/state'
import {Decoration, ViewPlugin} from '@codemirror/view'
import {openVersions} from '@mempipe/textify'

const text = {
  Strong: 'strong', Emphasis: 'emphasis', CodeSpan: 'code', Link: 'link', Image: 'link', TableHeader: 'strong',
  Fence: 'mark', Rule: 'mark', Underline: 'mark', TableDelimiter: 'mark',
  Hashes: 'mark', QuoteMark: 'mark', ListMark: 'mark', EmphasisMark: 'mark', CodeMark: 'mark', LinkMark: 'mark',
  Url: 'url', Label: 'label', Id: 'name', Key: 'keyword', Keyword: 'keyword',
}
const lines = {Heading: 'heading', SetextHeading: 'heading', Quote: 'quote', Code: 'block', Indented: 'block', Fence: 'block'}

export function decorate(version, doc, ranges) {
  const marks = []
  for (const {from, to} of ranges) {
    const walk = n => {
      const name = text[n.kind]
      if (name && n.from < n.to) marks.push(Decoration.mark({class: `md-${name}`}).range(n.from, n.to))
      const line = n.children && lines[n.kind]
      if (line) {
        for (let at = doc.lineAt(Math.max(n.from, from)); ; at = doc.line(at.number + 1)) {
          marks.push(Decoration.line({class: `md-${line}`}).range(at.from))
          if (at.to >= Math.min(n.to, to)) break
        }
      }
      n.children?.forEach(walk)
    }
    walk(version.nodes(from, to))
  }
  return Decoration.set(marks, true)
}

export function markdown(module) {
  const syntax = StateField.define({
    create: state => openVersions(module, state.doc.toString(), 'markdown'),
    update(version, {docChanged, changes}) {
      if (!docChanged) return version
      const edits = []
      changes.iterChanges((from, to, _from, _to, insert) => edits.push({from, to, insert: insert.toString()}))
      return version.apply(edits)
    },
  })
  const show = ({state, visibleRanges}) => decorate(state.field(syntax), state.doc, visibleRanges)
  const view = ViewPlugin.define(view => ({
    decorations: show(view),
    update(update) {
      if (update.docChanged || update.viewportChanged) this.decorations = show(update.view)
    },
  }), {decorations: plugin => plugin.decorations})
  return Object.assign([syntax, view], {syntax})
}
