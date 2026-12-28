// Highlights a CodeMirror document, and underlines its errors, from one Textify
// session. CodeMirror owns the text. The session follows it edit by edit.
import {Decoration, ViewPlugin, WidgetType} from '@codemirror/view'
import {openEditor} from '@mempipe/textify'

const classes = {
  Header: 'label', Label: 'label', Name: 'label', Value: 'label', Scalar: 'label', Quoted: 'label', String: 'label',
  Keyword: 'keyword', Participant: 'keyword', Note: 'keyword', Block: 'keyword', BlockEnd: 'keyword', Section: 'keyword', Tag: 'keyword', Key: 'keyword',
  Id: 'name', Node: 'name', Reference: 'name', True: 'name', False: 'name', Null: 'name',
  Start: 'value', End: 'value', Number: 'value',
  Comment: 'comment',
}

class Missing extends WidgetType {
  constructor(kind) {
    super()
    this.kind = kind
  }
  eq(other) {
    return other.kind === this.kind
  }
  toDOM() {
    const mark = document.createElement('span')
    mark.className = 'tx-missing'
    mark.title = this.kind
    return mark
  }
}

export function decorate(session, ranges) {
  const marks = []
  for (const {from, to} of ranges) {
    for (const token of session.tokens(from, to)) {
      const name = classes[token.kind]
      if (name) marks.push(Decoration.mark({class: `tx-${name}`}).range(token.from, token.to))
    }
    for (const {from: start, to: end, kind} of session.diagnostics(from, to)) {
      // Missing syntax has no text to underline.
      marks.push(start === end
        ? Decoration.widget({widget: new Missing(kind), side: 1}).range(start)
        : Decoration.mark({class: 'tx-error', attributes: {title: kind}}).range(start, end))
    }
  }
  return Decoration.set(marks, true)
}

export function follow(session, changes) {
  const edits = []
  changes.iterChanges((from, to, _from, _to, text) => {
    edits.push({from, to, insert: text.toString()})
  })
  session.apply(edits)
}

export function textify(module, language) {
  return ViewPlugin.define(view => {
    // CodeMirror counts every line break as one unit, so open its text and not
    // the file's, which may have CRLF.
    const session = openEditor(module, view.state.doc.toString(), language)
    return {
      decorations: decorate(session, view.visibleRanges),
      update(update) {
        if (update.docChanged) follow(session, update.changes)
        if (update.docChanged || update.viewportChanged) {
          this.decorations = decorate(session, update.view.visibleRanges)
        }
      },
    }
  }, {decorations: plugin => plugin.decorations})
}
