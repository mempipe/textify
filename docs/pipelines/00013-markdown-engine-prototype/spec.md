# Prototype Textify as the Markdown engine in a text editor

These decisions are about the prototype. The build that follows, if there is one,
gets a pipeline of its own, and can choose again. The measurements are in
[#80](https://github.com/mempipe/textify/issues/80).

### D1 — A line gives a list of the groups it opens

Proposed: awaiting operator approval.

> 1. How does a line open several groups?

`Language::place` still says where a line goes. A new hook, `Language::group`,
then gives the groups that the line opens, from the outermost in. Each has a
level, a name, and how much of the line comes before it. For `> - item` these are
a quote, a list, an item and a paragraph.

Levels go up from one group to the next, as they did between lines. Each open
quote or item adds 16 to the level of what is in it. So the tree still follows
from the lines alone, and an edit puts unchanged lines back as before.

A language that opens one group per line doesn't implement this hook.

#80 lists two other ways. Neither was built, so these are reasons and not
measurements:

- **The marks become groups, built from the tokens.** The engine would have to
  know which tokens open a group. In `>   more`, the same mark opens nothing.
- **A line is split into several rows.** Positions, line counts and edits all
  rely on one row for each line.

### D2 — The lexer's state holds the open quotes and items, at most 64

Proposed: awaiting operator approval.

> 2. What does the lexer's state have to remember about the open groups, and is a
>    limit on the depth acceptable?

For each open quote it remembers only that it is a quote. For each item it
remembers the marker's last character, and how far its text is indented. It also
remembers what kind of block is open.

The number of open groups varies, so the state can't have a fixed size. It has a
shared pointer to the list, and lines with the same open groups can share one
list. `Lexer::State` therefore has to be `Clone`, and no longer `Copy`. The other
languages keep their small states.

The limit is 64 quotes and items together. Deeper marks are text. A limit is
needed because every line reads the whole list, so without one a hostile note
takes time that grows with the square of its length. CommonMark sets no limit, so
this is a difference from it, though not one that a written note should reach.

### D3 — A block's first line is named again once its last line is known

Proposed: awaiting operator approval.

> 3. How does the engine decide about a line that depends on the next one? Can
>    inline syntax be parsed for a whole paragraph after its lines are known?

The lexer still reads one line at a time and never looks ahead. The language says
which lines belong to the block of the line before (`Language::joins`). When the
block's last line is known, the language can give the first line another name
(`Language::settle`). So `Title` becomes a heading once `===` ends its paragraph,
and a row becomes a table's header.

After an edit the engine finds the first line of the block that was edited, and
asks again. Only that line can change.

Yes, inline syntax can be parsed for a whole paragraph. D4 says when.

### D4 — Inline syntax is parsed when it is read, and isn't kept

Proposed: awaiting operator approval.

`**bold**` and links are parsed when an editor asks for the syntax of a range. The
language gets all lines of a block, through `Language::inside`. An edit doesn't
parse them, and they take no memory.

This keeps one rule simple: an edited document can't differ from a fresh one in
its inline syntax, because there is no older inline syntax to go stale.

The cost is that each read parses the visible paragraphs again, and a paragraph is
always parsed whole. One of 100,000 units takes 0.6 to 0.8 ms. Keeping the result
would make scrolling cheaper, but typing in that paragraph would cost the same.

`tokens`, `tree` and `pathAt` don't show inline syntax.

### D5 — An edit costs the lines whose state changes, and the lines of its block

Proposed: awaiting operator approval.

> 4. What does an edit cost?

- **Typing in a line** reads that line again. The engine also steps over the other
  lines of its paragraph, without reading their text.
- **Removing a `>`** reads the lines below it until one has the same open groups as
  before. If every line has its own `>`, that is soon. If a fence was open in the
  quote, it is all of the fence.

The most an edit can read again is the rest of the note. In 100,000 units, typing
took at most 0.18 ms, and removing a `>` 0.33 ms (95th percentile). Both are well
under the intent's targets.

### D6 — Languages that don't use this skip it, and pay a little

Proposed: awaiting operator approval.

> 5. Do languages that don't use this pay for it in time, memory or module size?

Yes, a little. #80 has the numbers.

- **JSON** has its own tree. Its memory and its module didn't change.
- **Mermaid and YAML** are slightly slower, and Mermaid uses 3 to 5% more memory in
  WebAssembly.
- **The editor's module** is 19% larger. Most hosts load all languages in one
  module, so they pay for Markdown's grammar whether they use it or not.

The step that looks for blocks is behind a constant, `Language::BLOCKS`. The
compiler removes it for the other languages.

### D7 — An editor asks for the tree of a range

Proposed: awaiting operator approval.

> 6. What does an editor need to ask for?

One new query was enough: `nodes(from, to)`. It gives the part of the tree that
overlaps the range or touches it, nested, with inline syntax, in UTF-16 positions.
Elements that are cut by the range keep their full position. Nothing in it is
specific to CodeMirror.

The editor asks again after each key and each scroll. It doesn't need the changed
ranges for this, because one screen is cheap to read whole.

A list of one kind in the whole text, such as headings, wasn't needed to draw
Markdown. An outline can still use `tree`. Link definitions will need such a list,
and the prototype leaves them out.

This is evidence against part of D1 of pipeline 00011, which returns only the
whole tree. That decision was about an outline, which reads everything. An editor
reads one screen, and there a range is much cheaper. The rules for the ends of a
range, which 00011 D1 feared, turned out to be short. That decision doesn't change
here. A real build would have to overturn it.

### D8 — Each editor state holds its own version of the document

Proposed: awaiting operator approval.

> 7. How does an editor read an older version?

`openVersions` gives a version that never changes. `apply` returns a new one, and
the old one can still be read and edited. The engine's snapshots already worked
this way, so this only gives JavaScript a handle to them. In CodeMirror, a version
is a field of the editor state. Undo, and a state that is never shown, need nothing
more.

A version's memory in WebAssembly is freed after JavaScript's garbage collector
finds that nothing refers to it. That can take a while, and WebAssembly memory
never shrinks. In normal notes this stayed under 12 MiB over 4,000 quick edits.
With 100,000 units on one line it reached 97 MiB, because each version holds its
own copy of that line.

A host that knows when it is done with a version could free it by hand. CodeMirror
doesn't say when it drops a state, so the prototype has no such call.
