---
status: in-progress
---

# Read footnotes in Markdown

## Problem

GitHub, Obsidian and most Markdown editors have footnotes. Textify doesn't:

```markdown
Text[^1].

[^1]: The note.

    Its second paragraph.
```

| Text | Read as |
| --- | --- |
| `[^1]` in the text | a `Link`, as every `[text]` is |
| `[^1]: The note.` | a paragraph that starts with a link |
| `Its second paragraph.` | indented code |
| `[^1]: word` | a link `Definition`, with `word` as its address |

So an editor shows part of a note as code, and can't tell a footnote from a link.

This is [#88](https://github.com/mempipe/textify/issues/88).

## Proposed outcome

An editor can show footnotes, and find the note for a reference, from the tree
alone. This is true when:

- `[^label]` is a reference, and `[^label]: ` starts a note. Each is an element of
  its own, and the label of each has an exact range.
- **A note holds blocks**, as a list item does: paragraphs, lists, fences, tables,
  quotes and other notes. A line belongs to it when it is indented by four columns.
  Blank lines between them don't end the note.
- A line of text right below a note's paragraph continues it without indentation,
  as in a quote.
- A note can be in a quote or a list item, and can start right below a paragraph.
- `[^1][^2]` is two references, and `[^1][name]` is a reference and a link.
- `[^1](address)` is a link, as on GitHub and in Obsidian.
- A reference in the text of a link stays a reference, as in `[see [^1]](address)`.
- A label has no spaces and no brackets in it. `[^a b]` and `[^]` are links, as today.
- References are found wherever a link is: in emphasis, headings, items, quotes and
  table cells. They aren't found in code, HTML, addresses and titles.
- After a stream of random edits, the tree matches a fresh parse. The edits add,
  remove and break notes, and change the indentation below them.
- Text made to be slow, such as many `[^`, is still read in time that grows with
  its length.
- The official CommonMark examples give the same results as before.
- Typing speed and module size are measured against `main`.
- The CodeMirror example shows footnotes, and the README describes them.

## Affected users and systems

Developers building editors on Textify, with CodeMirror now and on iOS and Android
later. Nothing is published yet.

20 of 6,565 Markdown files on one machine, most of them from npm and Rust packages,
have footnotes.

## Constraints

- **GitHub's rules are followed.** 56 texts were tried in Obsidian 1.15.1, and 46 of
  them on GitHub and in micromark 4.0.2. They agree on almost all of the rules above.
  Where they don't:

  | Text | GitHub | micromark | Obsidian | Here |
  | --- | --- | --- | --- | --- |
  | A note right below a paragraph | a note | a note | text | a note |
  | `---` right below a note | a rule | a rule | makes it a heading | a rule |
  | A blank line with spaces in it, inside a note | ends the note | goes on | goes on | goes on |
  | A blank line in a quoted note | ends the note | goes on | goes on | goes on |
  | `[^1](address)` | a link | a reference | a link | a link |
  | `[^1][name]`, if `name` is defined | a link | a reference and a link | a reference | a reference and a link |

  For a blank line GitHub ends the note even if the next line is
  indented, and then shows that line as code. That looks like a mistake.
- **`[^label]` is always a reference**, also when no note has that label. The others
  show it as text then. Textify reads `[text]` as a link without looking for its
  definition, so that adding one doesn't change other lines. The same reason
  applies here. An application can look for the note in the tree.
- Leave out numbering notes, reporting a missing note, and notes written inside a
  line, such as `^[text]`.

## Open questions

None.
