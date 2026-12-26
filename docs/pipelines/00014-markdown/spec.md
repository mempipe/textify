# Read Markdown for a text editor

### D1 — There is one tree, read whole or by range

Overturns: 00011 D1

> 1. Do `tokens`, `tree` and `pathAt` show what is inside a paragraph, or only the
>    query for a range?

They all do, because they all read the same tree. The prototype had two. `tree`
gave lines without inline syntax. `nodes` gave inline syntax, and cut each element
down to its own text. So the two disagreed about where an element starts and ends.
That caused a bug: `nodes(3, 4)` on `"a\n\nb"` failed, because a paragraph ended
before its own line break.

| Query | Gives |
| --- | --- |
| `tree(from, to)` | The nested tree, with inline syntax. All of it without a range. |
| `tokens(from, to)` | The leaves of that tree, as a flat list. |
| `pathAt(position)` | The leaf at a position, and what encloses it. |
| `changed()` | The ranges to read again after an edit. |

Four rules hold for the tree:

- The leaves are the whole text, in order, with no gap.
- An element covers everything in it, including marks and line breaks.
- A range gives the elements that overlap it or touch it, with their full
  positions. Their parents are always among them.
- An element that doesn't touch a changed range is as before, only moved. What
  encloses it can change.

`nodes` is removed. Inline syntax is still parsed when it is read, and isn't kept,
as D4 of pipeline 00013 says. This changes the last sentence of that decision, and
replaces the query of its D7.

An outline now also reads the inline syntax. For 100,000 units that takes about
2 ms more. The other way was to keep both trees and correct the bug. Then every
reader has to know which tree has what, and an outline can't see a link in a
heading.

00011 D1 returns only the whole tree. That part is overturned. Its other part
stays: JavaScript gets one object, already nested.

### D2 — The CommonMark examples are checked as HTML, in tests only

> 2. How are the official CommonMark examples checked when they give HTML and
>    Textify gives a tree, and does their license let us keep them in this
>    repository?

A test turns the tree into HTML and compares it with the example's HTML. It reads
only the tree and the text, so a wrong position gives wrong HTML. It is written in
Rust beside the Markdown crate, and needs no new dependency.

- **Exceptions** are listed by number, with a reason. A listed example that passes
  fails the test, so the list can't go stale.
- **Links:** Textify calls every `[text]` a link. The test looks up its definition
  in the tree, as an application would, and writes plain brackets if there is none.
- **GFM:** its specification has the same format. Only its examples for tables,
  strikethrough and task lists are used.

The license, CC BY-SA 4.0, lets us keep both files. They stay unchanged, in a
directory of their own, with a note that names the source, the author and the
license. They aren't part of the published crate. Nothing derived from their text
goes anywhere else, so the rest of the repository stays MIT.

Three other ways were rejected:

- **Compare with another parser's tree.** That checks its decisions, not the
  specification's.
- **Record Textify's tree for each example.** Someone would have to review 652
  trees by hand.
- **Write the HTML with a JavaScript package.** It is a new dependency, and the
  test would still have to build that package's tree.
