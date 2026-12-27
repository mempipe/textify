---
status: in-progress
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
when its text has brackets. In `[fetch(url[, options])](#fetch)` only `[, options]`
is a link, and `#fetch` is text. CommonMark and Obsidian read one link to `#fetch`.

This is [#87](https://github.com/mempipe/textify/issues/87) and
[#89](https://github.com/mempipe/textify/issues/89).

## Proposed outcome

An editor can show a wiki link and find where it goes from the tree alone. This is
true when:

- **Wiki links are read as Obsidian reads them.** It made them popular, so it is the
  standard here. A test lists the cases that were checked, and the version of
  Obsidian. The empty parts, the brackets, the tables and the addresses below were
  checked in 1.15.1.
- `[[…]]` and `![[…]]` are elements of their own, and the two can be told apart.
- The target, the fragment after the first `#`, and the alias after `|` each have an
  exact range. In `[[Page#One#Two|Alias]]` the fragment is `One#Two`.
- `[[#Heading]]` works. It has no target.
- `[[Page#]]`, `[[Page|]]`, `[[#]]` and `[[|a]]` are wiki links, and `[[]]` isn't.
- A wiki link may hold single brackets, as in `[[Notes [2024] draft]]`.
- In a table, `[[Page\|Alias]]` has an alias, as in Obsidian. A `|` without the
  `\` ends the cell, as it does today.
- They are found wherever a link is: in emphasis, headings, items, quotes and table
  cells. They aren't found in code, HTML comments, addresses and titles.
- An incomplete one, such as `[[Page`, doesn't change how the text after it is read.
- **A wiki link wins over an address after it.** `[[Page]](address)` is a wiki link,
  then text. In `[see [[Page]]](address)` the wiki link is the only link, as
  in Obsidian's editor. Its Reading view makes a second link of `see`.
- **An ordinary link with an address wins over single brackets in its text.** So
  `[fetch(url[, options])](#fetch)` is one link. `[a [b](x) c](y)` stays as it is,
  because the inner link has an address too.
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

Developers building editors on Textify, with CodeMirror now and on iOS and Android
later. Nothing is published yet.

Wiki links are always read, also in a document that wasn't written for a note app.
There, `[[Back to README]](../README.md)` is meant as a link to `../README.md`, and
GitHub shows it as one. 161 of 5,665 Markdown files from npm and Rust packages have
this form. Textify already reads its address as text today, and now calls the rest a
wiki link, as Obsidian does. Without an address after it, `[[a]]` is rare: at most 9
of those files have it outside code.

## Constraints

- The rule about single brackets is an exception to a rule of pipeline 00014, that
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
   an ordinary link today. Obsidian shows only the image, but its editor marks the
   wiki link.
