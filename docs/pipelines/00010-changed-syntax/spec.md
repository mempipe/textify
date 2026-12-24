# Say what syntax an edit changed

### D1 — Report what the parser read again, not what really changed

Proposed: awaiting operator approval.

The ranges are the stretches of text that the parser read again. They can hold
tokens that stayed the same. They always cover whole tokens, and the edits
themselves.

Finding exactly what changed would need a comparison of old and new tokens after
every edit. An application that needs it can compare the few tokens in the
ranges. The parser already knows what it read, so reporting that costs 0.03 to
0.1 µs for one edit, and about 100 to 130 bytes for each version that is kept.

The JSON parser reads several stretches for one edit, and leaves out the items
between them. All of them are reported, also the empty ones. The missing `]` of
an unclosed list is at the end of the text, where there is nothing to read.

An edit that puts back the same text parses nothing, but its line or tokens are
still reported. Moving marks through such an edit can cut them or drop them.

### D2 — The ranges belong to the version

Proposed: awaiting operator approval.

`changed()` is a question to a snapshot, like `version()`. A snapshot answers
for the step from the version before it. The result of `apply` stays as it was,
and `textify-yrs` offers the ranges through its snapshot without new code.

A new document reports all of its text, so an application can fill an empty
outline and update it in the same way. If an application skips a version, it has
to read the whole text again, or move the ranges it missed itself.
