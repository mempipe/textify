# Keep JSON damage local

### D1 — Skip a closing bracket that ends nothing, or probably ends too much

Recovery counts the open groups that wait for a `}` and for a `]`. A closing
bracket with nothing waiting for it becomes a one-unit error, and the list
around it goes on. That includes brackets after the outermost value.

When a `{` or `[` is missing, its partner instead closes a group further out.
Everything after it is then misplaced. So two more brackets are skipped when a
comma follows them:

- a `]` in an object
- the outermost group's own bracket, because only a list goes on with a comma

A `}` in an array is not skipped. That is what an unfinished list in a record
looks like, as in `{"l":[1,2},`, which is common while typing.

These results are accepted:

- `[1],` gives three errors instead of one: the bracket, a missing value and
  the array that isn't closed.
- In `{"data":[{"id":1],"next":2}`, the last record isn't closed. The `]` is
  skipped and the rest joins that record: three errors instead of one.
- Without a comma, as in `[1] [2]`, the text after the outermost value is
  still one error.

In three shapes the records after a missing bracket still end up in an object
that isn't theirs. Their members are read, but their braces are errors. A long
list then reaches the limit of 128 errors, where every edit parses the whole
document. The intent's first outcome isn't met for these:

- the missing bracket opened the list of records itself
- a `{` is missing in a list that is inside two or more objects
- a `[` is missing from a list that is directly inside the list of records

The bracket and the comma don't tell these apart from an unfinished list, and
an item may not depend on text after its comma. Removing the cost means
keeping edits local at 128 errors, which is in
[#18](https://github.com/mempipe/textify/issues/18).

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

### D3 — Read a group as a value when no comma comes before it

In an object, `"l"x[1]` has a bad value where the colon was. The list after it
is reported as a value without a key. Taking its bracket for a bad key would
leave the closing one unmatched.

After a comma, the bracket is still a bad key. `{"id":1,{"id":2}` is more
likely an object that isn't closed, and this way the next record's members and
its closing bracket end it.

Proposed: awaiting operator approval.

### D4 — Leave edits that add or remove a bracket to #18

Deleting the `{` of a record leaves a `}` that a group around it could wait
for. The item can't tell, so that edit parses the whole document, and so does
putting a `{` back. Later edits are local, except in the shapes D1 lists.
Telling an item which groups are open around it would need a change to the
engine that all nested languages share. That belongs with
[#18](https://github.com/mempipe/textify/issues/18).

Proposed: awaiting operator approval.
