# Decisions

### D1 — Blocks are branches, and their parts are sections

Proposed: awaiting operator approval.

The tree of an `alt` with an `else` is:

```text
Branch
  Block      alt saved
  Message    API-->>W: Done
  Branch
    Section  else failed
    Message  API-->>W: Try again
  Block      end
```

- It is the form that mindmaps, Gantt charts and headings have: a branch is a line, then
  everything inside it. An application walks all of them in the same way.
- `else`, `and` and `option` reuse `Section`, which means the same in a Gantt chart: the
  lines below it belong to it, up to the next one.
- The lines before the first `else` are in the block itself, not in a branch of their own.
  No line of the text starts that part.
- A row is a line. In `A->>B: x; loop y`, the row is first in the loop's branch. In
  `loop x; A->>B: y; end`, there is no branch. Both are rare, and their tokens are right.

### D2 — At most six blocks can be open

Proposed: awaiting operator approval.

To know what an `end` or an `else` belongs to, a line has to remember the open blocks.
Every line of a note keeps this state, also in notes without a diagram. Only two bytes
are free in it before it grows, and a larger one takes 2 to 7% more memory for ordinary
notes (00018 D2). Six blocks fit in those two bytes.

Below a seventh, the rest of the diagram is text without errors, as an unsupported diagram
is. An `end` can't be matched there, so any error would be a guess. Mermaid has no limit.

- The other way was to remember only how many blocks are open. That allows many more, but
  an `else` inside a `loop` would no longer be an error, which the intent asks for.
- **What would change this:** a real diagram with more than six. #23 would free some of
  the state.

### D3 — A participant is an `Id` where it is declared, and a `Reference` where it is used

Proposed: awaiting operator approval.

An editor that renames a participant has to change both, and one that lists them wants only
the first. In a Gantt chart these two tokens already have these meanings.

A name that is only used in a message has no `Id`. Mermaid makes a participant of it, and
an application that draws the diagram has to do the same.
