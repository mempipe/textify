---
status: draft
---

# Read wiki links and embeds in Markdown

## Problem

Obsidian and other note apps link notes with `[[Page]]`, and show one inside
another with `![[Page]]`. Textify doesn't know this syntax. It reads the inside as
an ordinary link, and the outer brackets as text:

| Text | Read as |
| --- | --- |
| `[[Page#section\|Alias]]` | `[`, a `Link` holding `Page#section\|Alias`, `]` |
| `![[sales.csv#chart]]` | `![`, a `Link` holding `sales.csv#chart`, `]` |

So an editor has to parse the text again to find the page, the section and the
alias.

There is a second problem in the same place. An ordinary link loses its address
when its text has brackets:

| Text | Read as | CommonMark |
| --- | --- | --- |
| `[[Back to README]](../README.md)` | A link on `[Back to README]`. The address is text. | One link to `../README.md` |
| `[fetch(url[, options])](#fetch)` | A link on `[, options]`. The address is text. | One link to `#fetch` |

The first form starts like a wiki link, but isn't one. It is common: 161 of 5,665
Markdown files from npm and Rust packages have it outside code, 1,168 times in all.
So wiki links can't be added without deciding who wins, and the same answer settles
the second row.

Obsidian 1.15.1 reads the first row as a wiki link, with the address as text after
it. It reads the second row as CommonMark does.

This is [#87](https://github.com/mempipe/textify/issues/87) and
[#89](https://github.com/mempipe/textify/issues/89).

## Proposed outcome

An editor can show a wiki link and find where it goes from the tree alone. This is
true when:

- `[[…]]` and `![[…]]` are elements of their own, and the two can be told apart.
- The target, the fragment after the first `#`, and the alias after `|` each have an
  exact range. In `[[Page#One#Two|Alias]]` the fragment is `One#Two`.
- `[[#Heading]]` works. It has no target.
- `[[Page#]]` and `[[Page|]]` are wiki links without the empty part, so a link
  doesn't change its kind while someone types in it. `[[]]`, `[[#]]` and `[[|a]]`
  aren't wiki links.
- In a table, `[[Page\|Alias]]` has an alias, as in Obsidian. A `|` without the
  `\` ends the cell, as it does today.
- They are found wherever a link is: in emphasis, headings, items, quotes and table
  cells. They aren't found in code, HTML comments, addresses and titles.
- An incomplete one, such as `[[Page`, doesn't change how the text after it is read.
- **A link with an address wins over the brackets in its text.** Both rows of the
  second table are one link, as in CommonMark. So is `[see [[Page]]](address)`.
  `[a [b](x) c](y)` stays as it is, because the inner link has an address too.
- `[text]` anywhere else is still always a link.
- After a stream of random edits, the tree matches a fresh parse. The edits add,
  remove and break every part of a wiki link, and the `(address)` after brackets.
- Text with many unmatched brackets is still read in time that grows with its
  length.
- The official CommonMark examples still pass, apart from a listed exception for
  each one that has `[[…]]` and is read differently because of it.
- Typing speed and module size are measured against `main`.
- The CodeMirror example shows wiki links, and the README describes both rules.

## Affected users and systems

The rule about the address differs from Obsidian in one form, `[[Page]](address)`.
So `[[Cat]](s)`, written to mean "Cat(s)", becomes a link to `s`. With a space
before the `(`, or two words inside it, it stays a wiki link.

Developers building editors on Textify, with CodeMirror now and on iOS and Android
later. Nothing is published yet.

Wiki links are always read. A standard document that has `[[a]]` in its text now
gets a wiki link there, where it had an ordinary one. That is rare: outside code, at
most 9 of the 5,665 files have it without an address. An application that doesn't
want wiki links can show the element as text.

## Constraints

- The rule about the address is an exception to a rule of pipeline 00014, that
  `[text]` is always a link, as in Lezer. Approving this intent approves it.
- No option to turn wiki links off. It would be a second grammar to test, and
  nobody needs it yet.
- A wiki link is on one line, and its parts are plain text. An alias such as
  `**bold**` isn't read as bold.
- Leave out finding the page, loading an embed, and giving a fragment or an alias a
  meaning, such as `^block` or an image's size. The application does that.
- Leave out letting an application add its own syntax. That is
  [#27](https://github.com/mempipe/textify/issues/27).
- Leave out footnotes. That is [#88](https://github.com/mempipe/textify/issues/88).

## Open questions

1. `[a [b][c]](address)` has a link with a label inside a link with an address.
   Which one wins? CommonMark's answer depends on whether `c` is defined, and
   Textify doesn't look that up.
2. May an image's text hold a wiki link, as in `![a [[Page]]](address)`? It may hold
   an ordinary link today. Obsidian reads only the image.
3. May a wiki link hold single brackets, as in `[[Notes [2024]]]`? Obsidian allows
   them. Then `[[0, 1], [2, 3]]` is a wiki link too.
