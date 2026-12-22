# Inline directives that span lines

### D1 — Let text after `}%%` advance the mode

Proposed: awaiting operator approval.

The intent keeps text after `}%%` in the directive's comment. If the lexer
also ignored that text, the `"]` in `}}%%"]` would not close its label. The
label would then take every later topic until another quote. So the lexer
reads the text for its next mode and emits no tokens for it.

This also applies to a directive on its own line. A brace after `}%%` now
ends a Gantt accessibility description, as in Mermaid.

### D2 — Split the first line only when the directive continues

Proposed: awaiting operator approval.

Read the text before the directive as usual, then emit the rest of the line
as one comment. In `A :1d %%{init: {` the end is now `1d`, where it used to
include the directive. A directive that closes on its line is not split, so
its text stays in the field or label as before.
