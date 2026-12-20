# Mindmap recovery

### D1 — Keep incomplete topics in the indentation tree

Proposed: awaiting operator approval.

Classify `Unknown` as an item. Leave leading `Unexpected` for Gantt errors.
The parser can keep its header flag without repeating the lexer's grammar choice.

### D2 — Recover unquoted labels on their own line

Keep the recognized ID, delimiters and label. Report a missing closer before
the line ending. Diagnose later rows independently, even when Mermaid would
read them as part of the same label. This keeps children under their topic.

### D3 — Allow icons to span lines

Decorations belong to the preceding topic. An icon continues until `)` or
the diagram boundary. Treating the next line as a topic could report an
error on valid icon content.

### D4 — Allow quoted descriptions to span lines

Ordinary and markdown strings have different terminators. Keep the quote
kind in the checkpoint. An open quote or icon can consume the remaining
topics and invalidate the suffix until repaired. This preserves intentional
multiline text for editors and automated repairs.

### D5 — Derive diagram-end diagnostics from the final lexer state

Include unclosed frontmatter in the same change. A physical line cannot
know whether more lines will follow. At EOF derive a zero-width diagnostic
without changing the tree. At a closing Markdown fence the host can emit
a missing guest token before the fence and reset its guest state.

### D6 — Extend the existing protocol

Proposed: awaiting operator approval.

Append the three error kinds. The compatibility dump groups both quote
kinds under 7 and uses 8 for icons. Restart uses the full Rust state.

### D7 — Reuse Mermaid whitespace rules

Proposed: awaiting operator approval.

Use the existing whitespace predicate for body indentation and after
frontmatter dashes. Keep unsupported headers and literal blocks as before.
General directive handling and changing the engine's line boundaries need
separate decisions in #42 and #45.
