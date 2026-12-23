# Read syntax from an editor session

### D1 — Count missing syntax at both ends of a range

Proposed: awaiting operator approval.

A token with text is in a range when it overlaps it. Missing syntax has no
text, so it is in the range when it is inside or at either end. The end of a
line is where a missing field usually is, and a view often ends there. Two
adjacent ranges can both return it.

`path_at` never returns missing syntax. It answers which token holds a unit,
and missing syntax holds none.

### D2 — Give each element its language

Proposed: awaiting operator approval.

An element's name is Rust's own, with the language beside it. Names repeat:
an `Item` is a topic in Mermaid and a list entry in YAML frontmatter. An
application looking for a topic would find both. Prefixed names would do the
same job, but the errors already have names without one, and they stay as
they are.

### D3 — Keep the 128 error limit for JSON ranges

Proposed: awaiting operator approval.

A JSON document keeps its first 128 errors. An error query for a range
filters that list, so it can miss errors far down a badly broken document.
It then agrees with the full list, which can't change. The token query reads
the tree and still finds the missing and invalid tokens there.

### D4 — Refuse old reads with the version that `apply` already checks

Proposed: awaiting operator approval.

`openEditor` refuses a transaction whose `base` isn't the current version.
Passing the version that the syntax was read from is enough. `openJson` and
`openOutline` instead remember every element they return, which would cost
something for each token on each scroll. Rust gets the same check as
`Session::apply_to`.

### D5 — Keep the CodeMirror example out of the package

Proposed: awaiting operator approval.

It is a private project in `examples/`, with exact versions and Vite to
bundle it. CI builds it and tests that the session follows CodeMirror's
transactions. Its look is only checked by hand.

CodeMirror's own commands package depends on Lezer's libraries, so they are
installed and partly bundled. No Lezer grammar is.
