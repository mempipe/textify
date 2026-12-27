# Read footnotes in Markdown

### D1 — A reference is never the label of a link

Proposed: awaiting operator approval.

`[a][^1]` is a link and a reference. The intent settles `[^1][a]`, and says that
`[^label]` is always a reference. This is the same rule for the other order.

GitHub reads the reference too. It shows `[a]` as text, also when `a` is defined. Here
any `[text]` is a link.

### D2 — A label can't end with a backslash

Proposed: awaiting operator approval.

`[^a\]` is text, because the backslash escapes the bracket. `[^a\]b]` is a link, as on
GitHub.

`[^a\\]` is a link too. Its backslash is itself escaped, so the label does end there.
But GitHub doesn't read it as a reference either. It hides a line `[^a\\]: text` as a
note, and nothing can refer to that note. So the rule here looks at one character, and
doesn't count backslashes.
