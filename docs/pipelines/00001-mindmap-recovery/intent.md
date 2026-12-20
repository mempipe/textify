---
status: in-progress
---

# Keep a mindmap branch while a topic is incomplete

## Problem

Deleting the closing bracket of `a[Docs]` moves its children to the topic above.
Some valid shapes also lose their children. An editor or a model trying to
repair the diagram gets no diagnostic telling it what is missing.

## Proposed outcome

Meet the [#13 acceptance criteria](https://github.com/mempipe/textify/issues/13)
in standalone Mermaid and Markdown fences.

- Keep recognizable fields, ranges and children during local errors. A real
  indentation change still moves a branch.
- Report missing and rejected syntax precisely. Preserve comments and
  frontmatter for extensions, including the whitespace cases in
  [#43](https://github.com/mempipe/textify/issues/43) and
  [#44](https://github.com/mempipe/textify/issues/44).
- Match a fresh parse after every edit, preserve old snapshots and share
  unaffected branches. Measure parse time, edit time and memory before and after.

## Affected users and systems

Mindmap authors, editor and extension developers, and models consuming
diagnostics through Rust or WebAssembly.

## Constraints

- Recover unquoted descriptions at the line boundary and interpret subsequent
  rows independently. This can differ from Mermaid 11.17.2.
- Allow quoted descriptions and icons to span lines. An open construct may
  temporarily consume later topics until its terminator or the diagram boundary.
- Avoid speculative diagnostics. Keep source text and UTF-16 offsets exact.
- Include end-of-diagram reporting for unclosed frontmatter in the same PR.
  Leave general directive handling (#42) and changes to line splitting (#45)
  separate.

## Open questions

None.
