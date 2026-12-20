# Mindmap recovery

### D1 — Keep incomplete topics in the indentation tree

Proposed: awaiting operator approval.

Classify `Unknown` as an item. Leave leading `Unexpected` for Gantt errors.
The parser can keep its header flag without repeating the lexer's grammar choice.

### D2 — Recover unquoted labels on their own line

Keep the recognized ID, delimiters and label. Report a missing closer at
the end of the line. For a lone final `}`, report the missing brace just
after it, before any trailing whitespace or comment. Diagnose later rows
independently, even when Mermaid would read them as part of the same label.
This keeps children under their topic.

### D3 — Allow icons to span lines

Decorations belong to the preceding topic. An icon continues until `)` or
the diagram boundary. Treating the next line as a topic could report an
error on valid icon content. An empty icon contributes no statement.
Keep its tokens and let the next statement on that line determine the row.
One indentation run can come before or after empty icons. They can also
follow a closed shape or icon without swallowing its trailing comment.

### D4 — Allow quoted descriptions to span lines

Ordinary and markdown strings have different terminators. Keep the quote
kind in the checkpoint. An open quote or icon can consume the remaining
topics and invalidate the suffix until repaired. This preserves intentional
multiline text for editors and automated repairs.

Skip empty quote pairs when finding the description. Keep a trailing comment
separate when the shape closer is missing after a quoted description.

Mermaid 11.17.2 rewrites double-quoted tag attributes before lexing. Track
the tag and attribute in the existing quote checkpoint so either can span
lines without rewriting source. A matching quote followed by `>` confirms
the attribute, even if its value contains a shape closer and `%%`.
In `a["<b title="]` the last quote could also close a label. Keep the
possible closer and comment visible on that row. Following the attribute
can hide later topics. Resume the body when both readings agree the label
has ended. A quote on a later topic alone does not justify a diagnostic
at the diagram boundary.

### D5 — Derive diagram-end diagnostics from the final lexer state

Include unclosed frontmatter in the same change. A physical line cannot
know whether more lines will follow. At EOF derive a zero-width diagnostic
without changing the tree. At a closing Markdown fence the host can emit
a missing guest token before the fence and reset its guest state.

### D6 — Extend the existing protocol

Proposed: awaiting operator approval.

Append the three error kinds. The compatibility dump groups all quote
states under 7 and uses 8 for icons. Restart uses the full Rust state.

### D7 — Reuse Mermaid whitespace rules

Proposed: awaiting operator approval.

Use the existing whitespace predicate for body indentation and after
frontmatter dashes. A lone CR only obscures the rest of the diagram when
it could bound a complete delimiter inside a frontmatter row. Dashes in a
value leave the diagram intact. Keep unsupported headers and literal blocks
as before. General directive handling and changing the engine's line
boundaries need separate decisions in #42 and #45.
