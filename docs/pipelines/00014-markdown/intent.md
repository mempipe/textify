---
status: draft
---

# Read Markdown for a text editor

## Problem

We want Textify to be the Markdown engine inside a text editor, starting with
CodeMirror. On `main` it still reads only headings, fences and frontmatter, and
calls every other line a paragraph. An editor can't show a list, a quote, a table,
bold text or a link from that.

A prototype showed that Textify can read these at typing speed, and that
CodeMirror can show them without a Lezer tree. Its
[findings](https://github.com/mempipe/textify/issues/80#issuecomment-8088373506)
recommend building it, with limits. It isn't ready to ship, for two reasons.

**It leaves out Markdown that real notes have.** HTML blocks, link definitions,
autolinks, task lists and strikethrough are read as plain text. So is `[the plan]`,
a link whose address is on a line of its own elsewhere in the note. Tabs are counted
wrong, and a table is missed when it follows other text in its paragraph.

**It was only compared with Lezer.** The official CommonMark examples weren't
run. Where the two parsers differ, nothing has shown which one is right.

## Proposed outcome

An editor can use Textify for Markdown. This is true when:

- Textify reads all of CommonMark, and tables, task lists and strikethrough as GFM
  does.
- The official CommonMark examples are read as they say. Each exception is listed,
  with its reason.
- `[text]` is always a link, as in Lezer, whether or not the note defines it. This
  departs from CommonMark on purpose:
  - `[text]`, `[text][label]` and `[text][]` are links, and `![text]` is an image.
  - Empty brackets such as `[ ]` aren't. At the start of an item, `[ ]` and `[x]`
    are a task's mark.
  - `[label]: address` is read as a definition. It doesn't change any other line.
- After a stream of random edits, the tree matches a fresh parse. The edits add,
  remove and break every kind of syntax, including link definitions.
- An editor can read the syntax of a range, with what is inside a paragraph, and
  can read an older version of the note. An outline can still read the whole tree.
- The CodeMirror example shows a note this way, with no Lezer tree. Undo works.
- In a note of about 100,000 units, typing takes less than 1 ms in the engine,
  including reading one screen. Any other small edit, such as removing a `>`, fits
  in one frame, 16 ms.
- Time, memory and module sizes are measured against `main`, for Markdown and for
  Mermaid, YAML and JSON. Mermaid, YAML and JSON pay no more than in the prototype.
- The README says how an editor uses this, and what the limits are.

## Affected users and systems

Developers building editors on Textify, with CodeMirror now and on iOS and Android
later. Nothing is published yet.

An application that reads Markdown today sees a different tree. Paragraphs and
lists are groups, and some lines are no longer paragraphs. For example, `---` under
text makes that text a heading.

## Constraints

- Start from `main`, and take from the prototype what fits. Its
  [decisions](https://github.com/mempipe/textify/blob/743172b93281b05800ae1377743e9bc969473c18/docs/pipelines/00013-markdown-engine-prototype/spec.md)
  are the starting point. Departing from one needs a decision here that says why.
- D1 of pipeline 00011 returns only the whole tree. This work may overturn it, as
  far as an editor needs to read a range. The whole tree stays available.
- The engine still knows no particular language, and nothing in what an editor
  asks for is specific to CodeMirror.
- Mermaid in fences and YAML in frontmatter keep working as they do now.
- Accept two limits of the prototype, and write them in the README:
  - At most 64 quotes and items can be open at once.
  - Older versions of a very long line use a lot of memory until JavaScript frees
    them.
- Leave out finding the definition of a link, and saying that one is missing. An
  application can do that from the tree.
- Leave out wiki links, embeds, footnotes and math.
- Leave out letting an application add its own syntax. That is
  [#27](https://github.com/mempipe/textify/issues/27) and
  [#28](https://github.com/mempipe/textify/issues/28).
- Leave out editor modules with fewer languages. That is
  [#59](https://github.com/mempipe/textify/issues/59).
- Leave out what an editor does with the syntax, such as continuing a list on
  Enter, hiding marks or showing a preview.

## Open questions

1. Do `tokens`, `tree` and `pathAt` show what is inside a paragraph, or only the
   query for a range?
2. How are the official CommonMark examples checked when they give HTML and
   Textify gives a tree, and does their license let us keep them in this
   repository?
