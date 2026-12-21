---
status: in-progress
---

# Keep Gantt descriptions open across comments

## Problem

In a multiline Gantt `accDescr` block, Textify treats the `}` in
`%% comment }` as the end of the description. It then reads the remaining
description and its real closing brace as tasks. Both get a false
`MissingColon` diagnostic in [#48](https://github.com/mempipe/textify/issues/48).

## Proposed outcome

- Keep the description open across ordinary full-line `%%` comments,
  including indented comments, even when they contain a closing brace.
- Preserve the source and UTF-16 positions. In the example, recognize
  only the task after the description and report no errors.
- Match a fresh parse when a brace is added to a comment and removed.

## Affected users and systems

Gantt authors and tools that use editor diagnostics to suggest repairs.

## Constraints

Preserve how Mermaid distinguishes comments, directive openers and
description text. A single `%` or a `%%` after description text does
not start a full-line comment. The split argument in #49 is separate.

## Open questions

None.
