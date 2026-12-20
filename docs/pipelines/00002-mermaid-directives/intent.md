---
status: in-progress
---

# Keep multiline Mermaid directives out of diagram content

## Problem

After a Mermaid header, Textify reads the later lines of a `%%{…}%%`
directive as diagram content. A setting can take a mindmap topic's
children, end a quoted label or icon, or cause a false diagnostic on
a valid diagram. [#42](https://github.com/mempipe/textify/issues/42)
includes examples for Gantt charts and mindmaps.

## Proposed outcome

- Preserve directive lines and their UTF-16 ranges without creating
  topics, tasks or diagnostics from their contents.
- Keep the surrounding hierarchy. After a directive, resume the same
  diagram or open construct, including a quoted label, an icon or a
  Gantt accessibility description.
- Match a fresh parse after edits that break and repair a directive,
  both standalone and in a Markdown fence.

## Affected users and systems

Gantt and mindmap authors, editors and tools that use Textify diagnostics
to suggest repairs.

## Constraints

- Cover directives on their own lines, including indented directives.
  Preserve the existing handling before the header. Joining diagram text
  on either side of an inline directive is outside this change.
- Keep source text intact. Do not interpret settings or diagnose them.
- Keep the current line boundaries. The assessment in #45 is separate.

## Open questions

None.
