# Inline directives that span lines

### D1 — Let text after `}%%` close what is already open

Proposed: awaiting operator approval.

The intent keeps text after `}%%` in the directive's comment. If the lexer
also ignored that text, the `"]` in `}}%%"]` would not close its label. The
label would then take every later topic until another quote. So inside a
quoted label, an icon or a Gantt accessibility description, the lexer reads
the text for the closer and emits no tokens for it. Elsewhere it ignores the
text. Reading it as a new line would let `}}%% accDescr {` after a comment
open a description and hide the tasks below.

This applies to any directive that spans lines, inline or on its own line.
A directive that opens and closes on one line reads as before.

### D2 — Split the first line only when the directive continues

Proposed: awaiting operator approval.

Read the text before the directive as usual, then emit the rest of the line
as one comment. In `A :1d %%{init: {` the end is now `1d`, where it used to
include the directive. A directive that closes on its line is not split, so
its text stays in the field or label as before.

### D3 — Accept a small cost when opening a document

Finding an inline directive means checking each line for a `%`. Opening the
10,000-topic benchmark takes about 0.03 ms longer natively (2–4%) and
0.08 ms longer in Wasm (4%). Typing and heap use don't change. This is an
accepted exception to the intent's constraint that diagrams without
directives stay as fast.
