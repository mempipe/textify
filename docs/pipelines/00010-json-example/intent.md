---
status: draft
---

# Try JSON in the CodeMirror example

## Problem

`examples/codemirror` only shows a Mermaid chart. Nobody can see how Textify
highlights JSON in an editor, or how it feels to type and repair JSON there,
without writing that editor first. Keys and string values can be told apart
since [#67](https://github.com/mempipe/textify/pull/67), but nothing shows it.

## Proposed outcome

The example offers a choice between Mermaid and JSON. This is true when:

- Choosing JSON opens a small JSON document. Keys, strings, numbers, and
  `true`, `false` and `null` each have a color that fits their meaning.
- The JSON document has a mistake in it, and the example underlines it. Typing
  the repair removes the underline.
- Someone can paste their own JSON and edit it.
- Mermaid looks and works as before.
- The tests check the colors and errors of JSON, and that the session follows
  edits to it. The look is checked by hand in a browser.

## Affected users and systems

Developers who want to see Textify in an editor, or start from the example.

## Constraints

- Change only the example and what the README says about it. No crate or
  package changes.
- Add no dependency. The example uses no Lezer grammar.
- Leave out folding, indenting and matching brackets. They need a way for
  CodeMirror's state to read the session, which is separate work.

## Open questions

None.
