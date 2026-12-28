---
status: in-progress
---

# Read Mermaid flowcharts

## Problem

Textify reads mindmaps, Gantt charts and sequence diagrams. It keeps a flowchart as plain
text. So an editor built on it can't highlight one, report its errors, or let someone edit
it as a picture.
This is [#111](https://github.com/mempipe/textify/issues/111).

```text
flowchart LR
  A[Start] --> B{Saved?}
  B -->|yes| C([Done])
  B -->|no| A
  subgraph later [Later]
    C --> D & E
  end
```

## Proposed outcome

An editor can draw a flowchart from Textify's tree, and change its text at exact positions.
This is true when:

- **A `flowchart`, `graph` or `flowchart-elk` header selects the new grammar**, with or
  without a direction, in a file and in a Markdown fence. The other diagrams read as before.
- **Each part has its own range:**
  - a node's ID, the marks of its shape, its label, and its class after `:::`
  - a link's ID, its arrow and its text, in `-->|text|` and in `-- text -->`
  - a subgraph's ID and title
- **Every shape in brackets, and every link that Mermaid accepts, is read**, at any length.
- **One line can hold several links**, as in `A --> B --> C & D`, and several statements,
  as in `A --> B; C --> D`.
- **Subgraphs nest in the tree**, at least 50 deep.
- **Other statements have a keyword and a value:** `direction`, `classDef`, `class`, `style`,
  `linkStyle` and `click`. The nodes that `class`, `style` and `click` name have their own
  ranges, so an editor can rename a node everywhere.
- **An unfinished label or link text affects no other line.** While someone types
  `A[Start`, the ID is still readable, the missing `]` is reported, and the lines below read
  as before.
- **A quoted label can continue on the next line**, as in a mindmap.
- **A link can end one line or start the next**, as Mermaid allows. So `A -->` with `B` on
  the next line has no error.
- **Errors are reported where Mermaid rejects the text:**
  - a shape that doesn't close, or closes with the wrong mark
  - a link without a node on one of its sides
  - a subgraph without its `end`, or an `end` without a subgraph
  - a keyword used as a node's ID, as in `A --> end`
- **What Textify doesn't read has no error**, and is kept as written.
- **After a stream of random edits, the tree matches a fresh parse.** The edits open and
  close subgraphs, labels and links, and change the header.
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
- **It doesn't check meaning**, such as whether a class or a link number exists.
- **Text without quotes ends on its line**, in a label and on a link. Mermaid lets it
  continue, so Textify reports a missing mark on some diagrams that Mermaid draws. Mindmaps
  already work this way. Otherwise a label that someone is typing would take the lines below.
- **These are kept as text:** `accTitle`, `accDescr`, what is inside `@{ … }`, and the
  properties in `style`, `classDef` and `linkStyle`.
- Leave out every other kind of diagram, also `swimlane-beta`, which uses the same grammar.

## Open questions

None.
