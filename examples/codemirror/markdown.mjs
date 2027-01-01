// Shows Markdown from Textify in CodeMirror, without a Lezer tree. Each editor
// state holds its own version of the document, so undo and a state that is
// never shown need nothing more.
import {StateField} from '@codemirror/state'
import {Decoration, ViewPlugin} from '@codemirror/view'
import {openVersions} from '@mempipe/textify'

const text = {
  Strong: 'strong', Emphasis: 'emphasis', Strikethrough: 'strike', CodeSpan: 'code', Link: 'link', Image: 'link',
  Autolink: 'link', WikiLink: 'link', Embed: 'link', FootnoteReference: 'link', Hashtag: 'label', Mention: 'label', Extension: 'label', TableHeader: 'strong', Html: 'code', Info: 'label', Entity: 'label', Title: 'label',
  CodeFence: 'mark', EndFence: 'mark', Rule: 'mark', Underline: 'mark', Delimiters: 'mark',
  Hashes: 'mark', QuoteMark: 'mark', ListMark: 'mark', EmphasisMark: 'mark', StrikeMark: 'mark', CodeMark: 'mark',
  LinkMark: 'mark', TaskMark: 'mark', CellMark: 'mark', NameMark: 'mark', Escape: 'mark', HardBreak: 'mark',
  Url: 'url', Label: 'label', Id: 'name', Key: 'keyword', Keyword: 'keyword',
}
const lines = {Heading: 'heading', SetextHeading: 'heading', Quote: 'quote', Code: 'block', Indented: 'block', Fence: 'block', HtmlBlock: 'block'}

export function decorate(version, doc, ranges) {
  const marks = []
  for (const {from, to} of ranges) {
    const walk = n => {
      const name = text[n.kind]
      if (name && n.from < n.to) marks.push(Decoration.mark({class: `md-${name}`}).range(n.from, n.to))
      const line = n.children && lines[n.kind]
      // The tree also has what only touches the range.
      if (line && n.from < to && from < n.to) {
        for (let at = doc.lineAt(Math.max(n.from, from)); ; at = doc.line(at.number + 1)) {
          marks.push(Decoration.line({class: `md-${line}`}).range(at.from))
          // An element ends with its line break.
          if (at.to + 1 >= Math.min(n.to, to)) break
        }
      }
      n.children?.forEach(walk)
    }
    walk(version.tree(from, to))
  }
  return Decoration.set(marks, true)
}

export function markdown(module, options) {
  const syntax = StateField.define({
    create: state => openVersions(module, state.doc.toString(), 'markdown', options),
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
