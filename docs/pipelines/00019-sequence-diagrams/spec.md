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
- A row is a line, and starts at most one branch. The lines below it are in the block or
  part that is innermost at its end. In `else z; opt b`, one branch holds what is in both.
  In `loop x; A->>B: y; end`, there is no branch. Both are rare, and their tokens are right.
- To place `end; loop x`, a row must tell an `end` from a keyword that opens a block. So
  `end` is a token of its own, `BlockEnd`.

### D2 — At most six blocks can be open

Proposed: awaiting operator approval.

To know what an `end` or an `else` belongs to, a line has to remember the open blocks.
Every line of a note keeps this state, also in notes without a diagram. Only two bytes
are free in it before it grows, and a larger one takes 2 to 7% more memory for ordinary
notes (00018 D2). Six blocks fit in those two bytes.

A seventh, and the rest of the diagram after it, is text without errors, as an unsupported
diagram is. An `end` can't be matched there, so any error would be a guess. Mermaid has no
limit.

- One other way is to remember only how many blocks are open. That allows many more, but
  an `else` inside a `loop` would no longer be an error, which the intent asks for.
- Another is to forget the outermost block when a seventh opens. Messages would still be
  read below it. But an extra `end` would no longer be an error, and the tree would be flat
  outside the innermost six. It needs more rules, for diagrams that are rare.
- **What would change this:** a real diagram with more than six. #23 would free some of
  the state.

### D3 — A participant is an `Id` where it is declared, and a `Reference` where it is used

Proposed: awaiting operator approval.

An editor that renames a participant has to change both, and one that lists them wants only
the first. In a Gantt chart these two tokens already have these meanings.

A name that is only used in a message has no `Id`. Mermaid makes a participant of it, and
an application that draws the diagram has to do the same.

### D4 — A keyword counts as soon as it is a word

Proposed: awaiting operator approval.

The intent says that an unfinished line affects no other line. There is one exception. On
the way to `participant`, someone types `par`, which opens a block. Until the next letter,
the lines below are in that block and its `end` is missing. Typing `EndUser` inside a loop
closes the loop in the same way.

Mermaid reads `par` and `End` as keywords too, so the tree and the error are right for that
text. Anything else would be wrong for someone who means `par`.

- An editor can wait a moment before it redraws the diagram, as many do.
- In a diagram with 10,000 messages, such a letter takes about 10 ms, and others 0.3 ms.
