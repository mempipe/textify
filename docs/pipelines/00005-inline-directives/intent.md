---
status: in-progress
---

# Keep inline directives that span lines out of diagram content

## Problem

Mermaid removes a `%%{…}%%` directive wherever it appears. Textify only
recognizes one that starts its line. When a directive opens after other
text and spans lines, Textify reads its later lines as diagram content.

- In a mindmap, the settings become topics. They take the children of the
  real topic, with no diagnostic.
- In a Gantt chart, the settings become tasks. A valid chart can get a
  false `MissingColon`.

[#52](https://github.com/mempipe/textify/issues/52) has examples.

## Proposed outcome

- Create no topics, tasks or diagnostics from the lines of an inline
  directive after its first. In the examples in #52, `b` stays under `a`,
  and the Gantt charts keep only their real tasks and report no errors.
- Keep the text before the directive as it reads today: a task, section,
  keyword, topic or comment, with its fields.
- After the directive, resume the same diagram or open construct, as for
  a directive on its own line.
- Preserve the source and UTF-16 positions. Match a fresh parse after
  edits that break and repair the directive, standalone and in a Markdown
  fence.

## Affected users and systems

Mindmap and Gantt authors, editors, and tools that use Textify's tree or
diagnostics to suggest repairs.

## Constraints

- Do not join the text on either side of a directive. Text after `}%%` on
  the closing line stays part of the comment, as it does for a directive on
  its own line. A label or task that continues there, such as the `]` in
  `a[x %%{…}%%]`, can still report a missing part.
- Leave directives that open and close on one line as they are. This
  includes the missed error for `x%%{init: {}}%%`.
- Do not interpret settings or diagnose them. Keep the current line
  boundaries (#45).
- Diagrams without directives stay as fast and as small as they are now.

## Open questions

None.
