# Keep JSON damage local

### D1 — Skip a closing bracket that no open group waits for

Recovery counts the open groups that wait for a `}` and for a `]`. A closing
bracket with nothing waiting for it becomes a one-unit error, and the list
around it goes on.

When a `{` or `[` is missing, its partner closes a group further out, and in
the end the outermost one. That used to turn the rest of the document into a
single error. So the outermost group's bracket is also skipped when a comma
follows it, because only a list goes on with a comma.

Two results of this rule are accepted:

- A comma after a complete document, as in `[1],`, now gives three errors
  instead of one. The bracket is an error, a value is missing, and the array
  isn't closed.
- Without a comma, as in `[1] [2]`, the text after the outermost value is
  still one error.

Proposed: awaiting operator approval.

### D2 — Recover an item first, then decide whether it can stand alone

A check used to run before recovery. It refused a damaged item when a quote
followed anything but `:`, `,`, `[` or `{`, which every missing comma or colon
causes. The whole document was then parsed.

Recovery now runs on the item and notes whether the item ended inside a
string or a group, or went too deep. Only then is the result refused. An item
is also refused when it has a closing bracket that its own groups don't
match, because the groups around it might.

Proposed: awaiting operator approval.

### D3 — Read a group without a key as a value

Where an object needs a key and finds `{` or `[`, recovery reports the missing
key and colon and reads the group as the value. It used to take the bracket
for a damaged key, which left the closing one unmatched.

Proposed: awaiting operator approval.

### D4 — Leave edits that add or remove a bracket to #18

Deleting the `{` of a record leaves a `}` that a group around it could wait
for. The item can't tell, so that edit parses the whole document, and so does
putting the bracket back. Every edit after it is local. Telling an item which
groups are open around it would need a change to the engine that all nested
languages share. That belongs with
[#18](https://github.com/mempipe/textify/issues/18).

Proposed: awaiting operator approval.
