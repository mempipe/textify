---
status: in-progress
---

# Say what syntax an edit changed

## Problem

An application can keep something for a whole document: an outline beside the
text, a chart drawn from a Mermaid file, or a list of all errors. After an edit
it doesn't know which syntax to read again, so it has to read all of it, however
large the document is.

For the visible text alone this matters less. Reading 3,000 units takes about
0.07 ms, and an application can compare them with what it shows.

The parsers know part of the answer, but it doesn't reach the application, and
it isn't enough:

- For JSON, the parser reports one range. Deleting the first `[` of a list of
  1,000 records reports units 0 to 28. The last `]`, about 31,000 units further
  on, becomes an error too, and the report misses it.
- For Markdown and Mermaid, it counts the lines it read again. Where they are
  can be worked out from that, but the session doesn't offer it.
- A transaction can hold several changes. They are applied one after another,
  so what the parser says describes only one of them.

This is the open half of [#14](https://github.com/mempipe/textify/issues/14).

## Proposed outcome

After each transaction, an application can ask which ranges of the new text it
has to read again. This is true when:

- Outside those ranges, every token is the same as before, only moved. That
  includes missing and invalid ones. An application that keeps the tokens of the
  whole document, moves them with the text and reads just those ranges again
  ends up with the tokens of a new session. Tests show this over streams of
  random edits, in Mermaid, Markdown and JSON, with one and with several changes
  in a transaction, and in broken text.
- The ranges cover no more than the text the parser read again. An edit that
  parses little reports little at any document size. An edit that parses the
  whole document may report all of it.
- Rust and WebAssembly give the same ranges.
- Plain text reports nothing.
- Editing takes about as long as before. Time, memory and module sizes are
  measured before and after.

## Affected users and systems

Developers building editors on Textify, with CodeMirror now and on iOS and
Android later. Nothing is published yet.

## Constraints

- A range may be larger than what really changed, such as a whole line, but
  never smaller. It can be empty, where missing syntax appeared.
- What encloses a token can change without the token being reported. When a topic
  of a mindmap is indented, the topics below it can get another parent, but their
  own lines stay the same. An outline has to work out the nesting again from the
  lines it keeps.
- JSON lists a document's first 128 errors. What enters or leaves that list only
  because of the limit isn't reported. The tokens in a range show every error.
- Leave out whether an edit changed syntax, errors or both, which #14 also
  mentions. Nothing needs it yet.
- Leave out parser counts for benchmarks. #16 can ask for them.
- Leave the CodeMirror example as it is, and add no bindings for iOS or Android.
  Walking the tree from JavaScript is a separate issue.

## Open questions

None.
