# Multiline Mermaid directives

### D1 — Preserve the surrounding mode

Proposed: awaiting operator approval.

Recognize a leading `%%{` after indentation and consume directive lines
as comments through `}%%`. A second directive may start on the closing
line. A quote, parenthesis or brace in a setting cannot end a description
or icon.

Store the suspended mode in `LexerState::Directive`. A separate flag
enlarged every line's checkpoint, even in diagrams without directives.
The compatibility dump keeps mode 4 for an open directive. Only the full
checkpoint is used to restart.

### D2 — Recover an unfinished directive at the diagram boundary

Proposed: awaiting operator approval.

An open directive consumes the remaining lines of its diagram, as before
the header. Do not diagnose a missing terminator or infer a repair from
the settings. A Markdown fence still ends the guest. An unfinished outer
label or icon keeps its own end-of-diagram diagnostic.
