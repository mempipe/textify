# Keep edits local at the damage itself

### D1 — Parse from the start, and leave out the items an edit doesn't touch

The engine used to pick a few items around an edit and parse them alone. The
grammar then had to guess what was around them, and declined when it couldn't.
Adding or removing a bracket, or typing in unfinished text, always hit that.

An edit now parses the document from its first character, but on a short text.
The engine leaves out runs of list items on either side of the edit, at every
level. The grammar calls `Builder::reuse` wherever an item may start, and the
engine puts the run back there. So the grammar never has to guess. It has
already read its way in.

For most edits that is 50 to 300 units, whatever the size of the document.

This replaces windows of siblings, and the entry points and checks they needed.
Another version was built first in this pipeline. It told a window which groups
it was in and which unit followed, and tried again with a larger window. It
couldn't handle the outermost brackets or the text around the outermost value,
and each of those would have needed a window of its own.

An edit inside one token still parses only that token.

### D2 — What an item may depend on

A run may go back only if a full parse would read it the same way there.

- **An item without errors** depends on its own text, the kind of list it is
  in, and the limit on depth. So it can move, for example when the object
  around its list loses its `{`.
- **An item with errors** may also depend on all the groups around it, and on
  the text after it up to the first unit of the next item. It goes back only
  into the same groups. If the edit may have changed that text, the item is
  parsed again.

In JSON, an item comes after a bracket or a comma. A group may also come after
a blank and a missing comma, as each record of a JSON Lines file does. Nothing
else may, because an error in the text before it could go on into it.

The list of errors stops at 128. While it is full, the engine reads later
errors from the tree, so an error token must say so with `is_error`. If a
repair leaves room in the list, that can visit the rest of the tree. At 10,000
records it took about 0.3 ms, and a full parse took 7 ms.

### D3 — Limit what looking and failing may cost

A new quote or bracket can change how the text after it is read. The grammar
then doesn't stop where the engine left items out. The engine puts about as
much text again back in, and parses once more.

All attempts together may parse a sixteenth of the document, or 512 units if
that is more. An attempt that would go past the limit isn't made, and the whole
document is parsed. Without a limit, an edit that has to read everything took
twice as long as a full parse.

Inserted text isn't counted, so pasting stays local. But it is parsed again if
the attempt fails, so an attempt is only made when more text is left out than
inserted.

Looking for items is limited too, to one child for every 64 units, or 1,024 if
that is more. In 100,000 numbers without commas there are none to find, and
looking through all of them took 14 times as long as a full parse.

### D4 — Follow a closing bracket to where it leads

Overturns: 00007 D1

This changes a rule of [00007](../00007-json-recovery/spec.md), D1. That rule
skipped a closing bracket in two cases, when a comma followed it. It couldn't
see the groups around an item, so in a nested list one wrong bracket ended
groups further out.

Now a bracket that would end a group further out is skipped if what follows
doesn't fit there. Several brackets in a row are followed together. In
`{"r":{"data":[ … }},{ … ]}}`, the second `}` would lead to the object `r`, and
a `{` can't follow a comma in an object. So that bracket is the extra one.

These parts of the old rule stay:

- A `]` in an object is skipped, unless the document ends there.
- The outermost group goes on after its bracket if a comma and a fitting item
  follow.

Any other text after the outermost value was one error. It is now read as a
list without brackets, so it keeps its syntax. That covers a missing outermost
`{` or `[`, and several values in a row, one on each line.

Three more rules came from comparing with Lezer:

- A bracket is skipped if what follows shows that it is in the way: any bracket
  before a colon, a closing one right before a key or a value, or an opening one
  between a value and its comma.
- An open string leaves out the commas, brackets and blanks at the end of its
  line. They were likely there before the string was typed.
- An object ends where a `{` or `[` starts a line without a comma before it. That
  is the next record, as in JSON Lines. Without this rule, an unfinished record
  took in all the records after it.

Every single wrong character was tried at 17,003 places in seven kinds of
document, before and after:

| | Before | After |
| --- | ---: | ---: |
| Errors in total | 79,692 | 38,864 |
| Documents with 100 errors or more | 292 | 39 |
| Documents where one error covers more than 50 units | 163 | 0 |

Some mistakes list more errors than before. Each of them used to be one error
that covered the whole document.

One of the 39 is a `[` typed before a value in a long object. The members after
it are then in a list, and each of them is an error. The text allows that
reading, so a rule can't avoid it.

The same was done against Lezer, with one more document that is pretty-printed:

| | Textify | Lezer |
| --- | ---: | ---: |
| Errors, lists of 2 records | 24,117 | 15,413 |
| Errors, lists of 60 records | 46,533 | 135,539 |
| Units marked, lists of 2 records | 13,081 | 112,278 |
| Units marked, lists of 60 records | 24,546 | 5,109,995 |

So Textify loses the syntax of much less text, but lists more errors in small
documents. Lezer is clearly better at about 1 mistake in 30. Most of those are a
bracket that could be meant, as in `"id":{0,`. A rule for that one was tried. It
helped 61 of the 17,003 places, so it isn't worth its code.

## What still parses the whole document

- **A bracket that moves records into another kind of group.** Without its `[`,
  a plain list is read as text after its first record. In JSON Lines, a `[` typed
  in a record takes in the records after it until its `]` is typed.
- **A quote with no other quote or line break after it.** The string is then the
  rest of the document. Lezer reads all of it too, but is faster: at 290,000
  units, 1.6 ms against 2.4 ms when the quote is typed, and 0.2 ms against
  0.7 ms when it is removed. For each letter in the string, Textify takes
  0.4 ms and Lezer 1.6 ms.
- **Values or members with no commas between them**, unless each one is an
  object or an array. For 40,000 members that takes 4.9 ms in Wasm. It took
  5.9 ms before this pipeline, and Lezer takes 0.9 ms.
- **A `]` typed between a comma and a blank**, as in `"b":[0,] 1, 2]`. The next
  section is about it.

That open quote is also the one case where Lezer marks far less: one or two
characters, not the rest of the document. Two things speak against copying it:

- It makes a half-typed sentence worse, because each comma in it adds errors.
  In a record without its closing quote, 1.3 errors become 3.2 on average.
- Whether a string is open depends on every quote after it. Items that were left
  out would need checking again whenever a quote is typed further on, so the
  engine would have to keep how far each item looked ahead, as Lezer does.

## What Lezer does about a stray bracket, and when to revisit it

In `"b":[0,] 1, 2]` the extra `]` ends the list, and the values after it are
read as members of the object. Without the blank, the bracket is skipped. With
it, this is what typing the `]` costs in Wasm, at 40,000 values or 10,000
records:

| The list holds | `main` | Now | Lezer |
| --- | ---: | ---: | ---: |
| Numbers | 3.9 ms, 128 errors | 4.4 ms, 128 errors | 0.1 ms, 1 error |
| Strings | 3.8 ms, 128 errors | 3.9 ms, 128 errors | 0.2 ms, 1 error |
| Records | 5.1 ms, 128 errors | 4.8 ms, 24 errors | 0.2 ms, 1 error |

Removing the bracket clears every error. The operator accepted this gap.

**Why there is no rule for it.** Two were tried:

- Skip the `]` if a number follows the blank. This breaks the rule that an edit
  equals a fresh parse. After `1` is replaced with `true`, the edit lists 1 error
  and a fresh parse 9, because only the number's own token is parsed again.
- The same for any number, `true`, `false` or `null`, with a check that stops
  those edits from parsing one token alone. It is correct, and typing the `]`
  then takes 0.03 ms. But it doesn't help strings, because a string could be the
  next key. And where the list really ends there, as in
  `{"b":[0,] 1,"k0":3, … }`, 5 errors become 128. Lezer lists 2.

A rule like the first one helped 484 of 111,096 single mistakes.

**What Lezer does instead.** It has no rule for this bracket. At an error it
tries several repairs, such as skipping the token or ending the list. It reads
on with each for a short stretch, and keeps the one with the lowest penalty.
Textify looks ahead and chooses once.

Lezer can choose wrong too. In `[0], 1, 2, … ]`, where the `]` is before the
comma, it takes 68 ms and lists 40,002 errors. Textify takes 4.5 ms and stops at
128.

**What copying it would take:**

- `Builder` must be able to go back to an earlier point: its tree, its errors
  and the runs of items it has put back.
- Every item must record how far the choice looked ahead. An edit in that text
  must read the item again, or the result won't equal a fresh parse. Only text up
  to the next item counts today (D2). This is the hard part.
- The tries need a limit, because a document can have an error at every item.

It could start small, by comparing only "skip it" and "end the list" at a
closing bracket. That might also replace some of the rules in D4. None of this
has been built or measured.

**When to revisit it:** if people hit this mistake in real documents, or if
another rule for a stray bracket seems needed. Compare against the 17,003
mistakes in D4, and add documents with a blank after each comma. The seven used
there have none.

## What costs more than before

The operator accepted these. The intent says that an edit that parses the whole
document must not take longer than before, so the second and third are exceptions
to it.

- **Short edits.** Deleting a comma or a colon takes about 12 µs in Wasm
  instead of 4 µs. Inserting a record takes about 3 µs natively instead of
  2.5 µs, and typing at the very start of a number 4.5 µs instead of 1 µs.
  Typing inside a token costs the same as before.
- **Documents of a few records.** An edit there that parses everything can take
  up to 0.01 ms longer.
- **Some edits that parse a long document.** Typing the `]` above in 40,000
  numbers takes 4.4 ms instead of 3.9 ms. The attempts that fail first parse 5%
  more text, which explains part of it.
- **Size.** Modules with JSON grow by 25 to 26 KB, which is 8% for the editor
  and 28% for JSON alone.
