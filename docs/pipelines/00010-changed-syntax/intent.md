---
status: draft
---

# Say what syntax an edit changed

## Problem

After an edit, an application doesn't know which text needs new colors or
error marks. It has to read all visible syntax again, as the CodeMirror example
does. On iOS and Android, text keeps its colors when it moves, and setting them
again costs time on every key press. An editor there should only touch what
changed.

The parsers know part of the answer, but it doesn't reach the application, and
it can be wrong to rely on:

- For JSON, the parser reports one range. Deleting the first `[` of a list of
  1,000 records reports units 0 to 28. The last `]`, about 31,000 units further
  on, becomes an error too, and the report misses it.
- For Markdown and Mermaid, it counts the lines it read again, but not where
  they are.
- A transaction can hold several changes. They are applied one after another,
  so what the parser says describes only the last one.

This is the open half of [#14](https://github.com/mempipe/textify/issues/14).

## Proposed outcome

After each transaction, an application can ask which ranges of the new text it
has to read again. This is true when:

- Outside those ranges, every token and every error is the same as before, only
  moved. An application that moves its own marks with the text and reads just
  those ranges again ends up with the same marks as a new session. Tests show
  this over streams of random edits, in Mermaid, Markdown and JSON, with one and
  with several changes in a transaction, and in broken text.
- Text that only moved isn't reported.
- For an edit that parses little, the ranges stay as small at any document size.
  An edit that parses the whole document may report all of it.
- Rust and WebAssembly give the same ranges.
- Plain text reports nothing.
- Editing takes about as long as before. Time, memory and module sizes are
  measured before and after.

## Affected users and systems

Developers building editors on Textify, above all native ones on iOS and
Android. In Rust, what applying a transaction returns may change. Nothing is
published yet.

## Constraints

- A range may be larger than what really changed, such as a whole line, but
  never smaller.
- JSON lists a document's first 128 errors. An error that enters or leaves that
  list only because of the limit isn't reported. The tokens in a range still
  show every error.
- Leave out whether an edit changed syntax, errors or both, which #14 also
  mentions. Reading the reported ranges answers it, and nothing needs it yet.
- Leave out parser counts for benchmarks. #16 can ask for them.
- Leave the CodeMirror example as it is, and add no bindings for iOS or Android.

## Open questions

None.
