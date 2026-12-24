---
status: in-progress
---

# Tell JSON keys from string values

## Problem

In `{"name": "Ana"}`, Textify calls both `"name"` and `"Ana"` a `String`. An
editor can't color keys and values differently, as most editors do, without
working out the difference itself.

To do that, an application has to look for the colon after each string. That
repeats a rule the parser already knows, once for every application: a
CodeMirror editor now, and editors on iOS and Android later. It is also
unreliable. The colon can be missing while someone types, or be outside the
range the application asked for.

YAML in Textify already has a `Key` token. Lezer tells the two apart in JSON.

[#66](https://github.com/mempipe/textify/issues/66) has the details.

## Proposed outcome

A string in the place of a key has its own kind, `Key`. A string value stays a
`String`. This is true when:

- The tokens in a range and the syntax at a position say which one it is, in
  Rust and in WebAssembly, without looking at the text around it.
- It works in broken JSON too. A string where a key belongs is a `Key`, also
  while its colon is still missing.
- When an edit turns a key into a value, or a value into a key, the kind
  follows. The result of every edit still equals a fresh parse.
- The errors, and which text an edit parses, stay the same.
- Opening and editing JSON are as fast as before, and use the same memory.
  Module sizes are measured before and after.

## Affected users and systems

Developers building editors on Textify. An application that looks for `String`
to find keys must look for `Key` instead. Nothing is published yet, so this
only affects code built from this repository. The changelog says so.

## Constraints

- Don't change how JSON is parsed or repaired, only what a key is called.
- A key that isn't a complete string, such as `name` without quotes, stays an
  error, as it is now.
- Leave the CodeMirror example as it is. Showing JSON in it, with folding and
  indenting, is separate work.

## Open questions

None.
