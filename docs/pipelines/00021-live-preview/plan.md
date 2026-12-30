# Plan

1. Make `packages/textify-codemirror`, with the existing editor's tests. Done.
2. Read links, footnotes and headings from Textify's tree, and draw from it. Done.
3. Write Enter, Backspace and pasting for that tree, with tests. Done.
4. Make `tree()` faster, until typing fits the time allowed. Done.
5. Show it in the CodeMirror example, and check it in browsers. Done.
6. Write its README, and change the architecture's rule. Done.
7. Give frontmatter colors, and show it as a form. Done.
8. Edit a table in its cells, and give both the design that the operator chose. Done.

## Verified

- **The existing editor's tests, and new ones for typing and shared text:**
  `moon run textify-codemirror:test`.
- **The types:** `moon run textify-codemirror:typecheck`.
- **The example still builds and passes its tests:** `moon run codemirror:build codemirror:test`.

These were done once, and no test keeps them.

**The example in headless Chromium and WebKit on a Mac.** The two gave the same results, and no
errors in the console:

- the caret in bold text and in code, and a ticked task
- a table: typing in cells, letter by letter at any place, its keys and menus, undo, a cell with a
  long text, and that nothing on the page moves when a cell is entered
- properties: each type, changing one, picking a day, renaming, adding, removing and undo
- a click on a wiki link and on a heading's link
- the arrow keys through a table, a code block and an image, down and back up
- Enter in a numbered list, and twice to end it
- switching to plain Markdown and back, which kept the line at the top
- a selection over a table and a code block, in dark colors
- frontmatter's colors, light and dark, also on a line typed into it
- both with the arrow keys, in and out again, in a narrow editor, and with taps on an emulated iPhone
- a table wider than the note: the cell in use comes into sight, and the handles stay there
- another person's changes around the cell and in its row, its columns and its text
- keys in a note that was only opened, with a form at its top, also after switching to Live Preview
- undo in a cell and in a property, with a note of 600 paragraphs around them
- scrolling away from a cell in use, and back
- the README's first example without a `host`. It asked the network for nothing.

**Shared text:** two editors with `y-codemirror.next` shared one note through 3,000 random edits
and undos. Both always had the same text, and looked the same as an editor that opens it.

**Properties and tables:** after each of 6,000 random edits, the npm packages `yaml` 2.9.1 and
`js-yaml` 4.3.2 read the same values as the form. Two editors with `y-codemirror.next` shared a note
through eight runs of 1,500 steps, with 2,792 actions from the menus. Both editors always had the same
text, and the forms and tables that were kept through the edits looked the same as new ones. That
library's undo kept the cell and the form that it was used in.

**Deleting beside hidden lines:** nine commands that delete ran at every place of five notes, with one
caret and with two. None of the 29,070 runs changed a line that was hidden, or removed a line break that
the block beside it needs. Every possible selection in these notes was deleted too, 10,590 in all. Each
time the text went, and a block above it stayed the same. So did 19,053 random deletions with two or
three carets and selections.

**Undo and redo:** 130 runs of up to 700 random steps with 11,409 undos and 3,832 redos, in both modes,
with 3,371 changes by someone else in between. These were above, between and inside the tables. In 4,955
of the undos and redos, an application also changed the text above from its own listener. Each undo and
redo went to the cell, the property or the text that it changed, and gave the text from before or after
that change. Undo of a new, moved or deleted row or column went to the cell it came from, and redo to the
cell it led to. 46 runs ended early, because someone else had written inside a row or a column that an
undo took back, or exactly where a redo put one. CodeMirror's history decides where such text goes.

**The caret and the focus:** two editors shared a note through 72 runs of 1,200 random steps, such as
clicks, keys, menus, undo and a change of the mode. Half used the editor's own undo, and half that of
`y-codemirror.next`. The cell in use always showed the note's text, and the text never had the focus
with its caret under a drawn block. The steps cut no emoji in half, because Yjs replaces the halves.
In 72 more runs an application added or took away an empty line at the top on each change of the text.
They used the editor's own undo, and gave the same result. So did 100 runs in which a program often
replaced the whole note, in one step or in two, with undo and redo right after it.

**Real notes:** 14,122 sections of Markdown files were drawn in both editors, and 41 differ. Those
we looked at are the differences in [D6](spec.md).

**Time in a note of 5,000 lines**, with CodeMirror's layout, in milliseconds. Each is the median,
then what 95 of 100 stay under. The Mac was busy. The two runs agreed within 1 ms, and these are
the slower ones. "Far" is a caret that jumps to another part of the note.

| | Existing, Chromium | This, Chromium | Existing, WebKit | This, WebKit |
| --- | --- | --- | --- | --- |
| Caret, nearby | 3.3, 9.3 | 2.8, 7.5 | 5, 11 | 7, 9 |
| Caret, far | 6.3, 9.1 | 5.1, 6.3 | 10, 13 | 7, 9 |
| Typing | 4.3, 5.0 | 5.9, 6.5 | 6, 7 | 6, 7 |

The existing editor parses only near what is on screen while someone types, and the rest later.
This one reads the whole note each time. With all of that work included, and without a browser,
typing takes 7 ms here and 8 ms in the existing editor. The form and the table editor add no time
that we could measure.

**What a page downloads**, minified and with gzip, in kB:

| | Existing | This |
| --- | --- | --- |
| CodeMirror itself | 88 | 88 |
| The editor and its parser, JavaScript | 89 | 24 |
| `editor.wasm` | – | 156 |
| Total | 177 | 268 |

`editor.wasm` also has Mermaid and JSON, so a page that uses those with Textify loads it once.

## Not checked

- Real phones and tablets, Firefox, screen readers, and typing with an input method.
- A visible browser window. The checks above ran without one.
