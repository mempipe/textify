---
status: in-progress
---

# Read syntax from an editor session

## Problem

An editor session can edit a document and list its errors, but it can't
say what the text is. To highlight a chart, or to find the comment or
frontmatter key under the cursor, an application has to open a second
parser. That keeps a second copy of the text and the tree, and every edit
has to be sent to both.

The error list always covers the whole document. An application can't ask
for the errors in the lines it is showing.

[#14](https://github.com/mempipe/textify/issues/14) has the details.

## Proposed outcome

From one session, in Rust and in WebAssembly, an application can ask for:

- The syntax at a position: the token there and what encloses it, such as
  its task or topic. Each has a kind and an exact UTF-16 range.
- The tokens in a range. Missing syntax in the range is included, and can
  be told apart from unexpected text.
- The errors in a range.

This is true when:

- It works for Mermaid, Markdown and JSON, including a diagram in a
  Markdown fence and YAML frontmatter. Plain text is told apart from a
  document with nothing to report.
- Rust and WebAssembly give the same answers, and the answers after a
  stream of edits match a freshly opened session.
- A query for a range doesn't walk the whole document. A test shows it by
  counting work.
- An edit based on syntax read from an older version is refused.
- An example, a small CodeMirror editor for Mermaid, highlights the visible
  text and underlines its errors from one session. It uses no Lezer grammar.
- Module sizes, WebAssembly memory and the cost of each query are measured
  before and after.

## Affected users and systems

Developers building editors on Textify, and applications that keep their
own data in comments or frontmatter keys.

## Constraints

- Leave change tracking in #14: which syntax an edit affected, and whether
  it changed syntax, errors or both.
- Keep one tree and one copy of the text in a session. Never send the whole
  tree to JavaScript as part of an edit.
- Don't change how any document is parsed, or what the existing error list
  returns.
- Plain-text editing still works without syntax, and the separate small
  modules still build. Parser statistics add nothing to production modules.
- Publish no bindings for a particular editor. CodeMirror is a dependency of
  the example only.

## Open questions

None.
