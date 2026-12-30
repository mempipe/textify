# Decisions

### D1 — One package, in TypeScript, that an application's bundler builds

Proposed: awaiting operator approval.

The editor is `packages/textify-codemirror`. It exports its TypeScript source and a CSS file,
as the existing editor does.

- **An application has one copy of CodeMirror**, its own. CodeMirror breaks with two, so the
  package lists it as a peer dependency.
- **There is no build step.** Nothing is published, and the applications that use it have a
  bundler. Publishing will need one, with JavaScript and type definitions.
- **`textify-wasm` now has type definitions**, which the editor's own type check needs.

### D2 — The editor reads the whole tree after each edit

Proposed: awaiting operator approval.

It calls `tree()` once for each version of the text, when something first asks for it. Moving
the caret reads nothing again.

- A definition can be anywhere in the note, and decides whether `[text]` is a link. So can a
  heading that `[[#Heading]]` goes to. A drawn table hides lines, which CodeMirror wants to
  know for the whole note.
- In a note of 5,000 lines this fits the time that the intent allows. The numbers are in
  [the plan](plan.md).
- The other way is to keep what each part of the note defines, and update it from `changed()`.
  That is a second incremental structure to keep right. It is worth it only if longer notes
  become slow.
- `tree()` itself became faster for this, in `textify-wasm`. Every host gets that.

### D3 — Enter, Backspace and pasting are adapted from CodeMirror's Markdown package

Proposed: awaiting operator approval.

The existing editor gets them from `@codemirror/lang-markdown`, which reads Lezer's tree. The
code in `typing.ts` does the same with Textify's tree, and has that package's MIT notice.

- People keep the behavior they know. Rules of our own would differ in many small cases.
- On 16,000 random notes and carets for each key, 1 in 700 gave another result where both
  parsers read the same lists and quotes. In the case we looked at, the caret was in spaces
  before a nested item.
- Where the parsers read a note differently, such as text right below a quote, the keys follow
  Textify.

### D4 — A bullet without text doesn't make a heading of the line above

Proposed: awaiting operator approval.

Someone types `- a`, then `  - ` below it to start a nested list. Until they type more, that is
a heading in CommonMark: `a` with an underline of `-`. Textify reads it that way too. The editor
shows `a` as ordinary text, and Enter turns the empty bullet into the next item after `a`.

- Otherwise `a` would jump to the size of a heading and back with each nested item.
- This is only in the editor. The tree still has the `SetextHeading`.
- An underline of one `-` in a list item is shown as text for good, if someone does mean it.

### D5 — Only the user's own caret opens Markdown

Proposed: awaiting operator approval.

A note opens formatted, with its caret at the start. The title's marks show after the user
moves the caret or types. In the existing editor any change of the text counted, so the title
opened when another person typed, or when a click ticked a task. Now a change counts only if it
also sets the caret, as typing does.

- **The note's caret is where the user is.** It goes along into a cell or a property, which stays
  drawn over it. So undo comes back to the cell, the property or the text of its change.
- **The editor's own undo keeps with each change in a cell or a property where it was, and where it led.**
  Undo goes to the first, and redo to the second, such as the cell of a new row. The caret isn't
  enough. After a redo the history can bring back the caret of another change, and two cells that a row
  doesn't have end at the same place.
- **The undo of a library for shared text only knows the caret.** Started from the text, it shows the
  Markdown of a table or a form, because it looks like another person's change. Among cells that a row
  doesn't have, it stays in the one in use.
- **The caret in the text is never on a hidden line.** When the text gets the focus, a caret under a form or a
  table goes to the line below. Without one, and for any other block, the block shows its text.
- **No deletion changes a block through its hidden lines.** It would join text to a line that nobody
  sees, or make the text below a table a row of it. The key goes into the block instead: into a cell, a
  property, or the line that was hidden. That holds for every command that deletes, and with more than
  one caret. A selection is deleted, or dragged away, and an empty line stays between a table and the
  text below it.
- **Alt with an arrow key can move a line into such a block**, as in plain text. The Markdown shows at
  once, and the same key moves the line on and out of it.
- **Marks in a line can still be hidden at the first key.** Typing at the start of an opened note goes
  before the `#` of its title. They show at that key, and undo takes it back.

### D6 — Where it differs from the existing editor

Proposed: awaiting operator approval.

These follow from how Textify reads Markdown:

- **A wiki link wins inside a link's text.** `[see [[A]]](address)` is a wiki link and text.
- **`+++` doesn't open frontmatter** ([#91](https://github.com/mempipe/textify/issues/91)).
- **Some notes are read more correctly:** HTML that starts with a tag of any name, links with
  brackets in their text, and footnotes of more than one paragraph.

These are the editor's own:

- **A click on a cell of a table** edits it in place ([D9](#d9--a-table-is-edited-in-its-cells)).
- **An address is pasted as a link** only if it has no spaces.
- **A card for an embedded page** shows the page's text or its path. It said where to open the
  page in the application, which only that application can say.

All the existing tests pass except these six, which had to change:

| Test | Why |
| --- | --- |
| An embed's card shows the page's text | the card's message is gone, as above |
| A resolved embed without text | the same |
| A table with wiki links in its cells: the row with `[see [[A]]](address)` | the wiki link wins |
| A wiki link inside a Markdown link | the same, so it now expects the wiki link |
| A link in a table opens on a click | the click edits the cell, and one with a key opens the link |
| A freshly opened note shows formatted | it sets the caret where it is, which now has to say that it is the user's |

One line in another test looked at Lezer's own tree, and is gone. Names and comments that named
the application are neutral now.

### D7 — Frontmatter's text has colors

The existing editor shows it like the text of the note. Here its lines have the code font, its
keys are muted, and its marks and comments are faint. The values keep the color of the text,
because they are what people read. The colors are the ones that the style sheet already has.

Links and emphasis inside a value aren't read, as before.

### D8 — Frontmatter is a form called Properties

The intent leaves out an editor for frontmatter. The operator asked for one in this pipeline
after seeing the note without it, so this decision replaces that line. How it works is below.

Proposed: awaiting operator approval.

- **The caret decides, as for a table.** The form is drawn when the caret is outside the
  frontmatter, and the YAML shows when it is inside.
- **The YAML is the only copy.** A field writes on each key, and only what differs. So undo,
  saving and shared text work as in the rest of the note, and there is no draft to lose. The new
  item of a list and the name of a new property are the exceptions, until Enter.
- **The value decides the field.** A type kept elsewhere would make one note look different in two
  places. A field changes only when the focus leaves it, or typing `true` would end at a checkbox.
- **Quotes are added when YAML needs them**, and for words that some readers take for true, false
  or nothing, such as `no`. `true`, numbers and dates are written plain, so typing one makes one.
- **An empty `tags` is a list.** It is the one name that means something here.
- **Someone can choose the type, and it is still the value that keeps it.** Choosing a type writes the
  value again: `[Draft]` for a list, `"true"` for a text. An empty value has no type to keep, so it is
  text. A date needs a day, so a text stays until someone picks one.
- **What the form can't edit, it shows as YAML.** Of 743 notes with frontmatter that we looked at,
  735 have nothing like that. Names below a name are shown without their marks, when each has only a
  text.
- **Left out:** moving a property, names and items suggested by the application, and a
  way to add frontmatter to a note that has none.

### D9 — A table is edited in its cells

The intent leaves this out too, and the operator asked for it in this pipeline. How it works is
below.

Proposed: awaiting operator approval.

- **A cell is a text area with the cell's Markdown.** An editor inside the editor would have its
  own undo and selection, which would have to agree with those of the note.
- **Only what is typed is written**, into the cell's own place between its pipes. Writing the table
  again from what is drawn could lose cells that a row has too many of, or what another person
  typed. A row that has no pipe at its ends gets them when a cell there changes, because text such
  as `- x` would otherwise make it a list.
- **The cell in use follows the changes of others.** It is kept as a place in the text. So a menu
  changes only the text that it moves, adds or takes away, and never the cells beside it. When the
  cell is taken away, or is the one that moves, editing ends. A row can end before the cell, so the
  header always says which column it is in.
- **The application can refuse a change**, as a `changeFilter` does. The cell or the field then shows
  what the note has. A menu changes a table as a whole or not at all, because a part could break it.
- **An arrow key goes into a cell**, and into a field of the properties, and not into the text.
- **A click on a link edits its cell.** Many cells hold only a link, and would have no other place to
  click. Ctrl or Command opens it. On a touch screen, it can't be opened from the table.
- **Alt with an arrow key moves a row, and not a column.** On a Mac, Option with the left or right
  arrow goes over a word, which people need in a cell.
- **The menus change whole lines.** Moving a row that someone else is typing in can lose what they
  type in that moment.
- **Left out:** dragging, which the operator ruled out for now, selecting several cells, pasting a
  grid, sorting, and setting widths.

### D10 — How tables and properties look

The operator chose this design from four prototypes. It puts the properties and the look of the
table from one together with the handles from another.

- **Properties are a grid.** A name is above its value, and short values are beside each other. In a
  narrow editor each has its own line. It is the editor's width that counts, and not the page's.
- **A value reads as people write it**, such as "Jan 15, 2027" or "Yes", until its field is in use.
- **A handle is at the edge of the row or the column that it changes.** It stays in sight when a wide
  table is scrolled. A bar above the table would cover the text there.
- **Actions are menus in words.** The row or the column is marked before it changes, in red before it
  is deleted.
- **Nothing moves when someone starts to edit.** The text area is over the cell, so a long text covers
  the cells beside it until it is left.
