---
status: in-progress
---

# Read hashtags, mentions and their values in Markdown

## Problem

People who write notes mark them with `#work/design` and `@alex`, and some write a value right
after, as in `#mood(8)` or `@due(2027-01-08)`. Textify reads all of this as text. So an editor
has to scan the note a second time, and repeat the parser's rules for code, links, escapes and
addresses to do it right.

This is [#125](https://github.com/mempipe/textify/issues/125),
[#126](https://github.com/mempipe/textify/issues/126) and
[#127](https://github.com/mempipe/textify/issues/127). They share their rules for names and
values, so they are one piece of work.

## Proposed outcome

An application can find every hashtag and mention, and what its parts say, from the tree alone.
This is true when:

- **`#work/design/mobile` and `@org/design/mobile` are elements of their own**, and the two can be
  told apart. The whole and each part have exact UTF-16 ranges. The text stays as it is written.
- **A name can have several words**, in quotes or with backslashes. `#"Product Design"` and
  `#Product\ Design` name the same tag. `#"AC/DC"` is one part, and `#AC/DC` is two.
- **Any hashtag can have a value right after it**, as in `#health/"body weight"(72.5)`.
- **A mention with a value is an extension only if the application recognizes its full name.**
  Any other mention stays one, and the parentheses after it are ordinary Markdown.
- **An unfinished or empty value of a known extension can be told from an unknown name.**
- **Existing Markdown is read as before.** `C#`, `a@b.com`, `url#frag`, `\#tag`, `#123`, code, HTML,
  link addresses, wiki links and frontmatter have no tags or mentions. What is unfinished never
  hides the Markdown after it.
- After a stream of random edits that make and break these, the tree matches a fresh parse.
- Text made to be slow is read in time that grows with its length.
- Ordinary Markdown, and notes full of tags, are measured against `main`.
- Native and web editors can use it, and the Live Preview editor shows it.

## Affected users and systems

Developers building editors on Textify, in the browser now and natively later. Nothing is
published yet.

## Constraints

- The application decides what a name or a value means: dates, reminders, lookup, completion and
  indexing. Reading a text never does anything else.
- No general way to extend a language. That is [#27](https://github.com/mempipe/textify/issues/27).

## Open questions

None. The [spec](spec.md) answers the ones in the issues.
