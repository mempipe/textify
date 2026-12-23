---
status: draft
---

# Keep edits local when the list of errors is full

## Problem

A JSON document lists its first 128 errors. While that list is full, every
edit parses the whole document, wherever the edit is.

One wrong bracket can fill the list. In `{"r":{"data":[ … ]}}`, a record that
loses its `{` misplaces every record after it, and each one adds errors. With
10,000 records, about 1.4 million characters, every keystroke then takes 16 ms
in the benchmark. In Chrome it can take several times that. An edit that stays
local takes about 0.005 ms.

[#18](https://github.com/mempipe/textify/issues/18) has the details. Pipeline
[00007](../00007-json-recovery/intent.md) left this case open.

## Proposed outcome

- While the list is full, an edit in a later record parses the same amount of
  text at 100, 1,000 and 10,000 records.
- The list is still the first 128 errors that a fresh parse finds. This holds
  over edits that fill the list and edits that leave room in it.
- The tree and the text still equal a fresh parse after every edit.
- When an edit leaves room in the list and few errors are left to find, it
  costs less than parsing the document.
- Valid documents open and edit as fast as before, and use the same memory.

## Affected users and systems

People editing broken JSON, and any later language built on the same nested
parser. JSON is the only one today.

## Constraints

- Keep the limit of 128 listed errors, and what the list contains.
- Don't change how any document is parsed. Misplaced records stay misplaced.
- An edit that adds or removes a bracket, typing in an open string, and typing
  at the end of unfinished text can still parse the whole document. They need
  a different change and stay in
  [#18](https://github.com/mempipe/textify/issues/18).

## Open questions

None.
