---
status: in-progress
---

# Keep a comment after a split directive argument out of Gantt tasks

## Problem

Mermaid can end a directive's word argument without `}%%`. When that
argument is on its own line in a Gantt chart, Textify treats a comment
after it, as in `true % note`, as a task. It then suggests adding a colon
to a valid chart. If the comment contains a colon, the false task appears
without any diagnostic.
[#49](https://github.com/mempipe/textify/issues/49) has the example.

## Proposed outcome

- Read the argument and its comment as one comment line. In the example,
  keep only the task named `Task` and report no diagnostics, with or
  without `}%%`.
- Accept the comments Mermaid 11.17.2 accepts there, including `x% note`,
  where one character comes before the `%`.
- Preserve the source and UTF-16 positions. Match a fresh parse when
  `}%%` is deleted and restored, standalone and in a Markdown fence.

## Affected users and systems

Gantt authors and tools that use editor diagnostics to suggest repairs.

## Constraints

- Keep reporting text after the argument that Mermaid rejects, such as
  `true word` and `true }% note`.
- Leave mindmaps, labels, icons and Gantt descriptions as they are.
  A single `%` does not start a comment there.

## Open questions

None.
