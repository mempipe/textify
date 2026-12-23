---
status: in-progress
---

# Keep JSON damage local

## Problem

One small mistake in a JSON document can cost far more than the mistake.

- Deleting one `{` or `[` turns everything after it into a single error. An
  editor loses the syntax of the rest of the file.
  [#56](https://github.com/mempipe/textify/issues/56)
- Deleting a comma or a colon parses the whole document, and so does each
  keystroke at that place. The damage is one record.
  [#57](https://github.com/mempipe/textify/issues/57)

Lezer handles both better. The benchmark in `benchmarks/recovery.mjs`
compares them.

## Proposed outcome

- After a missing `{` or `[`, the records after it keep their objects,
  members and own errors. An edit in one of them stays local. The operator
  accepted an exception: when the leftover bracket ends a group around the
  records, they can be misplaced, and edits there stay slow until
  [#18](https://github.com/mempipe/textify/issues/18) is done.
- A closing bracket that nothing matches is an error of its own.
- Deleting a comma or a colon, and typing there, parses the same amount of
  text at 100, 1,000 and 10,000 records. The operator accepted an exception:
  typing there can parse the whole document when the string after it starts
  with a character such as `]`.
- Every result equals a fresh parse, over edits that break and repair.
- Valid documents open and edit as fast as before.

## Affected users and systems

People editing JSON, and tools that highlight it or suggest repairs.

## Constraints

- An open string or bracket can still parse the whole document at the edit.
  That stays in [#18](https://github.com/mempipe/textify/issues/18).
- Change JSON only. A valid document keeps its tree.
- Keep the limits of 128 levels and 128 listed errors.

## Open questions

None.
