---
status: in-progress
---

# Read Mermaid sequence diagrams

## Problem

Textify reads two kinds of Mermaid diagram, mindmaps and Gantt charts. It keeps any other
kind as plain text. So an editor built on it can't highlight a sequence diagram, report
its errors, or let someone edit it as a picture.

An application that already edits all three kinds would need a second parser for this one.
This is [#109](https://github.com/mempipe/textify/issues/109).

```text
sequenceDiagram
  participant W as Web app
  W->>API: Save
  alt saved
    API-->>W: Done
  else failed
    API-->>W: Try again
  end
```

## Proposed outcome

An editor can draw a sequence diagram from Textify's tree, and change its text at exact
positions. This is true when:

- **A `sequenceDiagram` header selects the new grammar**, in a file and in a Markdown
  fence. Mindmaps and Gantt charts read as before.
- **Each part has its own range:**
  - a participant's keyword, name and label
  - a message's sender, arrow, receiver and text
  - a note's placement, participants and text
- **Every arrow that Mermaid accepts is read**, with `+`, `-` and `()` beside it.
- **Blocks nest in the tree.** These are `loop`, `alt`, `opt`, `par`, `par_over`,
  `critical`, `break`, `rect` and `box`. The parts of an `alt`, a `par` and a `critical`
  can be told apart.
- **Two statements on one line are two**, as in `A->>B: one; B->>A: two`.
- **Other statements have a keyword and a value:** `activate`, `deactivate`, `create`,
  `destroy`, `autonumber` and `title`.
- **An unfinished line affects no other line.** While someone types `A->>`, the sender and
  the arrow are still readable, and the missing receiver is reported.
- **Errors are reported where Mermaid rejects the text:**
  - a message without a receiver or a colon
  - a block without its `end`, or an `end` without a block
  - an `else`, `and` or `option` in the wrong block
- **What Textify doesn't read has no error**, and is kept as written.
- **After a stream of random edits, the tree matches a fresh parse.** The edits open and
  close blocks, and change the header.
- **Its speed is compared with Mermaid's own parser**, for opening a diagram and for an edit.
- **Other documents cost no more than on `main`**, in time and memory. The module's size is
  measured.
- The rules are checked against Mermaid 11.17.2. The README says what is read and what
  differs.

## Affected users and systems

Developers building editors on Textify, with CodeMirror now and on iOS and Android later.
Nothing is published yet.

## Constraints

- **Textify only reads.** Drawing the diagram and writing an edit are the application's.
- **It doesn't check meaning.** Mermaid rejects `deactivate A` when `A` isn't active, and
  `create participant C` when no message to `C` follows. Textify reports neither.
- **These are kept as text:** `accTitle`, `accDescr`, `link`, `links`, `properties`,
  `details`, and what is inside `@{ … }`.
- Leave out every other kind of diagram. Each is its own piece of work.

## Open questions

None.
