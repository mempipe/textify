---
status: in-progress
---

# Read the syntax tree from an editor session

## Problem

An outline or a live chart needs to know what is inside what: which topics are
under a topic, which tasks are in a section, which members are in an object.
Textify's tree holds this. In Rust an application can walk it. In JavaScript it
can't, and neither can a host that uses `Session`, such as a later bridge to
Swift or Kotlin.

Two queries on a session come close, but neither shows the tree:

- `tokens` gives a flat list, without the lines or groups the tokens are in.
- `pathAt` goes from one position up to the document, never down.

So the application either asks for the path of every token, or works out the
nesting again itself. That repeats rules the parser already has. For a mindmap,
it has to compare indentation and know that the header isn't a topic. For JSON,
it has to match brackets, also where one is missing.

This is [#70](https://github.com/mempipe/textify/issues/70).

## Proposed outcome

An application can read the whole syntax tree from an editor session. This is
true when:

- The tree has every line, group and token, in order and inside what holds it.
  Each has its kind, its language and its exact range. A line can be told apart
  from a token of the same name, such as a Gantt section and its keyword.
- It works in Rust and in WebAssembly, with the same answers, for Mermaid,
  Markdown and JSON, also in broken text. Plain text is told apart from an empty
  document.
- It is the parser's own tree. After a stream of edits, it matches the tree of a
  new session.
- A test builds the outline of a mindmap, a Gantt chart and a JSON document from
  it, without looking at indentation or brackets. That includes tasks before the
  first section, and blank and comment lines between topics.
- Module sizes are measured before and after, and the time to read is measured.

## Affected users and systems

Developers building editors on Textify, with CodeMirror now and on iOS and
Android later. Nothing is published yet.

## Constraints

- Give the tree as it is. Don't change how any document is parsed. Markdown and
  frontmatter have no nesting today, so an application still has to nest those
  itself. [#72](https://github.com/mempipe/textify/issues/72) is about that.
- An unclosed frontmatter block is reported by `tokens` and `diagnostics`, and
  isn't in the tree. Leave that so.
- Send the tree only when an application asks for it, never as part of an edit.
- Leave out reading a part of the tree, such as a range or the children of one
  node. An outline and a chart read all of it, and `tokens` already covers the
  visible text.
- Leave out updating a kept tree from `changed()`. An application reads the tree
  again after an edit.
- Leave the CodeMirror example as it is, and add no bindings for iOS or Android.

## Open questions

None.
