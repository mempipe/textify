# Say what syntax an edit changed

### D1 — Report what the parser read again, not what really changed

Proposed: awaiting operator approval.

The ranges are the stretches of text that the parser read again. They can hold
tokens that stayed the same. They always cover whole tokens, and the edits
themselves.

Finding exactly what changed would need a comparison of old and new tokens after
every edit. An application that needs it can compare the few tokens in the
ranges. The parser already knows what it read. Reporting that adds no measurable
time to an edit, and about 100 to 130 bytes to each version that is kept.

The JSON parser reads several stretches for one edit, and leaves out the items
between them. All of them are reported, also the empty ones. The missing `]` of
an unclosed list is at the end of the text, where there is nothing to read.

This needs every edit to be parsed. Both parsers used to skip that when an edit
put back the same text. The ranges then needed a rule of their own, because
moving marks through such an edit can still cut or drop them. The operator chose
to remove the shortcut instead. Replacing all of a 100,000-unit text with itself
now takes about 1 ms in JSON, not 0.02 ms.

Moving a kept token takes about as long as reading one. So the ranges save little
reading for an application that keeps every token. They help one that keeps few,
or that does more work for each, such as drawing a chart.

### D2 — The ranges belong to the version

Proposed: awaiting operator approval.

`changed()` is a question to a snapshot, like `version()`. A snapshot answers
for the step from the version before it. The result of `apply` stays as it was,
and `textify-yrs` offers the ranges through its snapshot without new code.

A new document reports all of its text, so an application can fill an empty
outline and update it in the same way. If an application skips a version, it has
to read the whole text again, or move the ranges it missed itself.
