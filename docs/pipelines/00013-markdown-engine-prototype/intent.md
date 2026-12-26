---
status: in-progress
---

# Prototype Textify as the Markdown engine in a text editor

## Problem

We want Textify to be the Markdown engine inside a text editor, starting with
CodeMirror. Today it reads headings, fences and frontmatter, and calls every
other line a paragraph. The rest of Markdown needs three things that Textify
can't do yet. It isn't known whether it can do them at typing speed.

**One line can open several groups.** The first line here starts a quote, a list
and an item:

````markdown
> - item
>   more
> - next
````

A line can now stay in the innermost group, open one group, or end some. It
can't open three. Quotes and lists also nest to any depth. And a line can stay
in a quote without a `>` of its own, so its place depends on what is open.

**A line can depend on the lines around it.** The lexer reads one line, and
knows only the state before it.

- `Title` is a paragraph, until the next line is `===`.
- A row is a table's header only if the next line is `| --- | --- |`.
- `**bold**` or a link can start on one line and end on a later one. Without its
  end, it is plain text.

**An editor needs the part of the tree on the screen.** After each key, a session
can give a flat list of tokens for a range, the path at one position, or the
whole tree. Reading the whole tree of a note of 124,780 units takes about 1.0 ms,
and turning it into a Lezer tree another 0.5 ms. The tokens of one screen take
0.03 ms. With inline syntax the tree will be larger.

This is [#80](https://github.com/mempipe/textify/issues/80).

## Proposed outcome

We know whether to build Textify's Markdown this way, from a prototype that
works. This is true when:

- The prototype reads one example of each problem, as CommonMark does, or GFM for
  tables:
  - quotes, lists and items, including `> - item`, nested lists, and a fence in
    an item,
  - an underlined heading and a table,
  - bold text and a link, including ones that span two lines.
- After a stream of random edits, its tree matches a fresh parse. The edits add,
  remove and break each of these.
- CodeMirror shows this syntax by reading Textify directly, with no Lezer tree.
  Undo works.
- The cost is measured, in the engine and in CodeMirror, for typing in a long
  list, typing in a long paragraph, and removing a `>` at the start of a long
  quote. In a note of about 100,000 units, typing should take less than 1 ms in
  the engine. Removing the `>` may take longer, but should fit in one frame,
  16 ms.
- It is known what this costs Mermaid, YAML and JSON in time, memory and module
  size.
- The findings are written in #80, with a recommendation: build it this way,
  build it with limits, or don't build it.

A clear "don't build it" also meets this outcome. Missing one of the times above
is a finding, not a failure of the work.

## Affected users and systems

Developers building editors on Textify, with CodeMirror now and on iOS and
Android later. Nothing changes for them yet, because this is a prototype.

## Constraints

- Answer the engine's half first. If it can't read this Markdown, or is far too
  slow, stop and report before building the CodeMirror half.
- Leave `main` as it is. The prototype stays on its branch unless the operator
  decides to merge it. What is built for real gets a pipeline of its own.
- The engine still knows no particular language, and an incremental edit still
  equals a fresh parse.
- Nothing in what an editor asks for may be specific to CodeMirror. Edits go in.
  Changed ranges, and the syntax of a range, come out, in UTF-16 positions.
- Leave out the full Markdown grammar. One example of each problem is enough.
- Leave out wiki links, embeds and footnotes.
- Leave out letting an application add its own syntax. That is
  [#27](https://github.com/mempipe/textify/issues/27) and
  [#28](https://github.com/mempipe/textify/issues/28).
- D1 of pipeline 00011 decided against reading a range of the tree. The prototype
  may give evidence against that, but doesn't change the decision.

## Open questions

1. How does a line open several groups?
2. What does the lexer's state have to remember about the open groups, and is a
   limit on the depth acceptable?
3. How does the engine decide about a line that depends on the next one? Can
   inline syntax be parsed for a whole paragraph after its lines are known?
4. What does an edit cost?
5. Do languages that don't use this pay for it in time, memory or module size?
6. What does an editor need to ask for?
7. How does an editor read an older version?

#80 explains each one, and lists options for the first.
