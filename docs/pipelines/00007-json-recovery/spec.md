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

#### What stays slow, and how to revisit it

A leftover bracket that this rule doesn't skip ends the nearest group of its
kind. When that group is around the list of records, every later record is
misplaced. Its members are read, but its braces are errors. A long list then
reaches the limit of 128 errors, where every edit parses the whole document.
Examples, each with one mistake:

| Document | Mistake |
| --- | --- |
| `{"r":{"data":[ … ]}}` | a record's `{` is missing, or its `}` is doubled |
| `{"data":[{"m":[{},{}]}, … ]}` | the `[` of `m` is missing |
| `{"data":[[1,2],{}, … ]}` | the `[` of `[1,2]` is missing |
| `[ … ]` | its own `[` is missing |

These are two separate problems:

1. **The records are misplaced.** The text allows both readings, so some
   guesses will be wrong. A better rule can move the wrong guesses, but not
   remove them. An item also can't look past the comma after it, or editing
   the next item could change it.
2. **Every later edit parses everything.** This is the engine's limit and not
   part of the ambiguity. It is the next step, in
   [#18](https://github.com/mempipe/textify/issues/18), which has the design
   notes.

`misplaced_records` in `tests/recovery.rs` holds these documents to a full
parse, so it fails when the engine improves. The last row of
`moon run benchmarks:recovery` measures one.

Two rules were tried and rejected:

- **Skip a `}` in an array when the item before it has a `:`.** It fixes the
  missing `{` in the first example. It also skips the `}` after `{"l":["a","v":1},`, where a `]`
  is missing, and puts the next records into `l`.
- **Skip a `]` in an object only when the member before it has no colon.** The
  unclosed last record keeps its single error. But a list with one item or
  none, as in `"l":"a"],`, then misplaces the records after it.

### D2 — Recover an item first, then decide whether it can stand alone

A check used to run before recovery. It refused a damaged item when a quote
followed anything but `:`, `,`, `[` or `{`, which every missing comma or colon
causes. The whole document was then parsed.

Recovery now runs on the item and notes whether the item ended inside a
string or a group, or went too deep. Only then is the result refused. An item
is also refused when it has a closing bracket that its own groups don't
match, because the groups around it might.

One case from #57 stays slow. In `"s"x"]x"`, a letter was typed where the
colon was, and the string after it starts with `]`. Recovery takes `x"` for
the end of a string that lost its opening quote, so the real quotes no longer
pair up. This needs a string that starts with a character such as `]`. The
same guess keeps the damage small when someone types a `"` inside a string,
which is far more common. A better guess would have to look past the end of
the item, and then an item couldn't be read alone. The operator accepted this
case as an exception in the intent.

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
putting a `{` back. Later edits are local, except in documents like those D1 lists.
Telling an item which groups are open around it would need a change to the
engine that all nested languages share. That belongs with
[#18](https://github.com/mempipe/textify/issues/18).

Proposed: awaiting operator approval.
