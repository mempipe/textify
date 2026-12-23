# Keep edits local at the damage itself

### D1 — Tell a grammar what is around a fragment

Proposed: awaiting operator approval.

A fragment used to know only how deep it was. When a record had a `}` with
nothing to close, it couldn't tell whether a group around it was waiting for
that bracket. When a record ended inside a string, it couldn't tell whether the
document ended there too. Either way, the whole document was parsed.

`parse` and `recover` now get the kinds of the groups around the fragment
instead of a depth. `Builder::after` gives the one unit that follows the
fragment, and `None` at the end of the document.

A fragment may depend on its own text, on those groups and on that unit, and on
nothing else. One unit is enough for JSON, because every rule that looks past a
bracket asks only for the next character that isn't a space or a bracket. When
that character is itself a closing bracket, the fragment asks for more text, as
in D2.

At the end of the document, text whose brackets aren't closed is complete. That
is what makes typing there local.

### D2 — Try again with more of what follows

Proposed: awaiting operator approval.

A string without its closing quote ends at the next quote, which is often in
the next record. An object without its `}` takes in the next records in the
same way. `recover` can now answer `Unfinished`, and the engine then tries the
same group again with about twice as much of what follows.

An edit at a quote or a bracket takes a few tries, and parses up to 663 units
in the benchmark. Asking for all of the text that follows instead would parse
half the list.

### D3 — Read the errors past the first 128 from the tree

Proposed: awaiting operator approval.

The tree always has every error. Only the list stops at 128. The engine used to
parse everything while the list was full, because it couldn't tell which errors
came after the last one listed.

It now counts the errors in the part it replaces, to find their place in the
list. When a repair leaves room, it reads the next errors from the tree. A
grammar's error tokens must say so with `is_error`, as the line languages
already do.

Reading them parses no text, but it does visit the tree up to the next error.
If no other error follows, that is the rest of the document. At 10,000 records
it took 1.7 ms, and a full parse of that document took 4.3 ms. It happens only
when a repair takes the list from 128 errors to fewer. Keeping a count of
errors in every group would avoid it, but valid documents would pay for that in
memory.

### D4 — Limit what failed attempts may cost

Proposed: awaiting operator approval.

Some edits still parse the whole document, and every failed attempt before that
is extra. Without a tight limit, putting back a `{` in a nested list took twice
as long as a full parse.

So failed attempts together may parse a sixteenth of the document, or 256
units if that is more. Only the first attempt may be longer, and only if it
stops before the end of the document. A group that isn't closed there can turn
out to be closed at its last unit, and then all of that work is lost.

Edits that parse everything take as long as on `main` at 1,000 and 10,000
records. In a document of a few records they can take about 0.01 ms longer,
because the 256 units are then most of the document.

The limit also gives something up. Typing in a string that runs to the end of a
long document could be up to five times faster than a full parse. Allowing it
made removing that string's quote twice as slow, which the intent rules out.

## What still parses the whole document

The intent accepts the first three. The operator accepted the last one in
[00007](../00007-json-recovery/spec.md).

- **A bracket that moves the records after it into another group, or back.** In
  `{"r":{"data":[ … ]}}`, that is a missing `{` or an extra `}`. The edits
  after it are local.
- **A quote with no other quote or line break after it,** and typing in that
  string.
- **Opening or closing the outermost list or object.** A `]` typed before a
  value in a plain list closes it too. The text after it is then one error, and
  an edit in that text parses everything as well.
- **Typing where a colon was, before a string that starts with `]`.**
