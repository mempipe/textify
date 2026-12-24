---
status: draft
---

# Read the syntax tree from an editor session

## Problem

An outline or a live chart needs to know what is inside what: which topics are
under a topic, which tasks are in a section, which members are in an object.
Textify's tree holds this. In Rust an application can walk it. In JavaScript it
can't, and neither can a host that uses `Session`, such as a later bridge to
Swift or Kotlin.

A session answers two questions about syntax today, and neither is enough:

- `tokens` gives a flat list, without the lines or groups the tokens are in.
- `pathAt` goes from one position up to the document, never down.

So the application has to work out the nesting again from the tokens. That
repeats rules the parser already has. For a mindmap, it has to compare
indentation and know that the header isn't a topic. For JSON, it has to match
brackets, also where one is missing.

This is [#70](https://github.com/mempipe/textify/issues/70).

## Proposed outcome

An application can read the tree of the whole text, or of a range, from an
editor session. This is true when:

- It gets every line, group and token there, in order, with its kind, its
  language, its exact range and how deep it is. What encloses the range is
  included. From that alone, the application can rebuild the tree.
- It works in Rust and in WebAssembly, with the same answers, for Mermaid,
  Markdown and JSON, also in broken text. Plain text is told apart from an empty
  document.
- The answers are those of the parser's own tree. After a stream of edits, they
  match a new session.
- Reading a range doesn't walk the whole document. A test shows it by counting
  work.
- A test builds the outline of a mindmap, a Gantt chart and a JSON document from
  it, without looking at indentation or brackets.
- Module sizes are measured before and after, and so is the time to read.

## Affected users and systems

Developers building editors on Textify, with CodeMirror now and on iOS and
Android later. Nothing is published yet.

## Constraints

- Give the tree as it is. Don't change how any document is parsed. Markdown has
  no nesting today: its headings, and the lines of a diagram in a fence, are all
  directly under the document. An application still has to nest those itself.
- Send the tree only when an application asks for it, never as part of an edit.
- Leave out reading only the direct children of one node. It would help with a
  very long list, where an application wants the items without what is in them.
  Reading all of a 100,000-unit JSON list takes about 3 ms, so nothing needs it
  yet.
- Leave out updating a kept tree from `changed()`. Reading all of the tree again
  takes about 0.1 ms for a mindmap of 100 topics, and about 6 ms for one of
  4,800.
- Leave the CodeMirror example as it is, and add no bindings for iOS or Android.

## Open questions

None.
