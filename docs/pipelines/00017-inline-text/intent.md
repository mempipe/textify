---
status: draft
---

# Read inline Markdown in text that has no blocks

## Problem

Some text has Markdown's inline syntax but isn't a Markdown document. Text taken from
a PDF is one example. An application wants its bold text and links, but `# 12` and
`1. Scope` are ordinary text there.

Textify always reads blocks first, and an application can't turn that off:

| Text | Read as |
| --- | --- |
| `# 12 **bold**` | a `Heading` |
| `1. Scope` | a `List` |
| `[a]: b` | a `Definition` |

An application can avoid this today, one line at a time. It puts `x ` before the line,
and takes 2 from every position it gets back. Nothing that starts with `x ` is another
block. This gave the right inline syntax for each of 31,472 lines of real documents,
and for 300,000 random lines. The one exception was a line that starts with spaces and
then a `\r`.

So this work makes such an application simpler. It doesn't make something new possible,
unless a text has more than one line.

This is [#92](https://github.com/mempipe/textify/issues/92).

## Proposed outcome

An application in Rust can read the inline syntax of a text directly. This is true
when:

- One function takes a text and gives its elements: emphasis, code, links, images, wiki
  links, footnote references, strikethrough, HTML, entities, escapes and line breaks.
- They come in the same form as a document's tree gives them: in order, with exact
  ranges and how deep each is. The leaves are the whole text, with no gap.
- Nothing in the text is a heading, a list, a quote, a fence, a table, a definition, a
  footnote, an HTML block, a rule or frontmatter.
- **The whole text is read as one paragraph.** So emphasis can go over a line break. A
  blank line doesn't end anything. An application that wants each line or each
  paragraph on its own reads them one by one.
- For text that is a paragraph in a document, it gives the same elements as the
  document does. A test compares the two, over real and random text.
- It is the same code that reads a paragraph, not a second parser.
- Reading a document costs the same as on `main`, in time and in module size.
- The crate's documentation has an example.

## Affected users and systems

Applications in Rust that use Textify for all of their Markdown, including text that
isn't a document. One is known. An editor doesn't need this. Nothing is published yet.

## Constraints

- It is a function in `textify-markdown`, not a language of its own. This text is short
  and is read once, so it needs no edits, snapshots or stored lines.
- Leave out JavaScript. Nobody needs it there yet.
- Leave out options to turn off parts of the inline syntax. `[1]` is a link and `[^1]`
  is a footnote reference, as in a document. An application can treat them as text.
- Leave out decoded values, such as an address without its escapes.

## Open questions

None.
