---
status: in-progress
---

# Keep edits local at the damage itself

## Problem

Someone writing JSON has an open string, list or object most of the time. Each
of these edits parses the whole document again:

- Adding or removing a bracket.
- Typing in a string that isn't closed yet, when no line break ends it.
- Typing at the end of text whose brackets aren't closed yet.
- Any edit at all while 128 errors are listed. One wrong bracket in
  `{"r":{"data":[ … ]}}` can fill that list, because it misplaces every record
  after it.

With 10,000 records, about 1.4 million characters, that takes 11 to 16 ms in
the benchmark. In Chrome it can take several times that. An edit that stays
local takes about 0.005 ms.

[#18](https://github.com/mempipe/textify/issues/18) has the details.

Lezer, the parser CodeMirror uses, still does better in two groups of edits:

- **Speed.** It is faster when someone adds or removes the outermost closing
  bracket, or types before or after the outermost value.
- **Recovery.** One wrong bracket can make the rest of a document a single
  error, which loses its syntax. A `]` typed in a record of a plain list does
  that, and so does a missing outermost `{`. In a nested list, a wrong bracket
  misplaces every record after it. Lezer marks 1 to 4 characters.

## Proposed outcome

- Each edit listed above parses the same amount of text at 100, 1,000 and
  10,000 records. That includes the edit that repairs the damage.
- The result still equals a fresh parse: the tree, the text and the first 128
  errors. This holds over edits that break and repair, and over edits that
  fill the list of errors and leave room in it.
- Valid documents open and edit as fast as before, and use the same memory.
- Lezer is no faster in the edits listed above, and one wrong bracket doesn't
  make the text around it lose its syntax.

Some edits still parse the whole document, because they change how most of it
is read:

- A bracket that moves the records after it into another kind of group, or
  back. The edits after it are local.
- A quote that opens a string with no other quote or line break after it, and
  typing in that string. The string really is the rest of the document.

## Affected users and systems

People editing JSON, above all while they type new records or work on minified
text. Also anyone who writes a grammar for the nested parser, because what a
grammar must provide changes. JSON is the only such language today.

## Constraints

- Don't change how a valid document is parsed. A broken one may be read
  differently if that keeps more of its syntax.
- Keep the limits of 128 levels and 128 listed errors, and what the list
  contains.
- Don't change Mermaid, Markdown or YAML. They use the line parser.
- An edit that parses the whole document must not take longer than it does
  today.

## Open questions

None.
