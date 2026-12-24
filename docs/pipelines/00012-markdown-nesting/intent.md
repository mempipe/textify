---
status: in-progress
---

# Nest Markdown headings and the diagrams in fences

## Problem

An outline of a note needs to know what is under each heading. A chart drawn
from a diagram in a note needs to know which topic is inside which. Textify's
tree doesn't say. For Markdown it is a flat list of lines:

````markdown
# Plan
## Team
Text
```mermaid
mindmap
  root
    Docs
    Demo
```
After
````

- `## Team` isn't inside `# Plan`, and `Text` isn't inside either.
- `Docs` isn't inside `root`. The same mindmap in a file of its own does nest,
  and so do the tasks of a Gantt chart in their section.
- Nothing says which lines belong to the fence.

So an application has to compare the number of `#`, the indentation of topics
and the fence lines itself. That repeats rules the parsers already have.

A smaller problem is in the same code. In a mindmap, the first line is the
header, and a later line with the same text is a topic. The lexer knows which is
which, but calls both a `Label`. The parser therefore remembers on its own
whether it has seen the header, and Markdown has to reset that at every fence.
The same fact is kept in two places that must agree.

This is [#72](https://github.com/mempipe/textify/issues/72).

## Proposed outcome

The tree of a note shows what is inside what. This is true when:

- What follows a heading is inside it, up to the next heading of the same or a
  higher level. Text before the first heading is directly under the document.
- A fence is one group, from its opening line to its closing line. Text after it
  is under the heading that the fence is under, not in the fence.
- Inside its fence, a diagram has the same nesting as in a file of its own. This
  also holds in broken text, and when the fence is never closed.
- `pathAt` names a topic's parents, its fence and its headings.
- A test builds the outline of a note, and of a mindmap and a Gantt chart inside
  it, from the tree alone. It doesn't look at `#`, indentation or backticks.
- After a stream of edits, the tree matches a fresh parse. The edits add, remove
  and change the level of headings, open and close fences, and break and repair
  the diagrams in them.
- The header line of a diagram has a token kind of its own, and no parser
  remembers whether it has seen the header.
- An edit still parses only the lines it did before. Time, memory and module
  sizes are measured before and after. That includes changing a heading at the
  start of a long note.

## Affected users and systems

Developers building editors on Textify, with CodeMirror now and on iOS and
Android later. Nothing is published yet.

An application that reads a note sees two changes:

- `tree()` and `pathAt` have groups that weren't there.
- The header line of a diagram is no longer a `Label`. This also applies to a
  diagram in a file of its own.

## Constraints

- Change only the nesting and the header's token. What counts as a heading, a
  fence, a topic or an error stays the same.
- A diagram in a file of its own keeps its tree.
- The engine still knows no particular language. If it needs a new way to end a
  group, that can't mention Markdown or Mermaid.
- Leave frontmatter flat, in Markdown and in Mermaid. An outline or a chart
  doesn't need it nested.
- Leave out lists, quotes and the other Markdown that Textify doesn't parse.
- `changed()` still lists only tokens to read again. An application reads the
  tree again after an edit if it needs the nesting.
- Leave the CodeMirror example as it is, apart from the header's new token.

## Open questions

None.
