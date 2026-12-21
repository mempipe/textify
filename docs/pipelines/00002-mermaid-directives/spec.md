# Multiline Mermaid directives

### D1 — Preserve the surrounding mode

After the header, recognize a leading `%%{` after indentation only when
a directive name can follow. In `%%{}` there is no name. Keep the next
topic or task in the diagram. A second directive may start on the closing
line of the first.

Store the suspended mode and the part of the directive that continues
on the next line in `LexerState::Directive`. A separate flag
enlarged every line's checkpoint, even in diagrams without directives.
The compatibility dump keeps mode 4 for an open directive. Only the full
checkpoint is used to restart.

### D2 — Establish the directive boundary before reporting a missing closer

Mermaid 11.17.2 can remove a word argument without a closing `}%%`.
When `%%{init:` precedes `end"]`, the word is the argument and the quote
still closes the label. Resume the surrounding mode on that line. Hiding
the line can cause a false diagnostic even after a later directive closes.

An object can span lines. Quotes, parentheses and braces in the settings
cannot end a label, icon or description. Keep the usual diagnostic for a
genuinely unfinished outer construct. Never diagnose the settings.
Before the header, keep the existing explicit delimiter rule. A Markdown
fence always ends the guest.
