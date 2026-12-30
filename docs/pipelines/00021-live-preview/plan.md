# Plan

1. Make `packages/textify-codemirror`, with the existing editor's tests. Done.
2. Read links, footnotes and headings from Textify's tree, and draw from it. Done.
3. Write Enter, Backspace and pasting for that tree, with tests. Done.
4. Make `tree()` faster, until typing fits the time allowed. Done.
5. Show it in the CodeMirror example, and check it in browsers. Done.
6. Write its README, and change the architecture's rule. Done.
7. Give frontmatter colors, and show it as a form. Done.
8. Edit a table in its cells, and give both one look. Done.

## Verified

- **The existing editor's tests, and new ones for typing and shared text:**
  `moon run textify-codemirror:test`.
- **The types:** `moon run textify-codemirror:typecheck`.
- **The example still builds and passes its tests:** `moon run codemirror:build codemirror:test`.

These were done once, and no test keeps them.

**The example in headless Chromium and WebKit on a Mac.** The two gave the same results, and no
errors in the console:

- the caret in bold text and in code, and a ticked task
- a table: typing in cells, all its keys, a new row, its actions, undo, and a cell of two lines
- a click on a wiki link and on a heading's link
- the arrow keys through a table, a code block and an image, down and back up
- Enter in a numbered list, and twice to end it
- switching to plain Markdown and back, which kept the line at the top
- a selection over a table and a code block, in dark colors
- frontmatter's colors, light and dark, also on a line typed into it
- the properties form: typing, Tab, a checkbox, items, a new property, undo and redo, and the arrow
  keys into its text and out again
- the README's first example without a `host`. It asked the network for nothing.

**Shared text:** two editors with `y-codemirror.next` shared one note through 3,000 random edits
and undos. Both always had the same text, and looked the same as an editor that opens it.

**Properties and tables:** after each of 6,000 random edits, the npm packages `yaml` 2.9.1 and
`js-yaml` 4.3.2 read the same values as the form. Two editors with `y-codemirror.next` shared a
note through four runs of 4,000 steps. One run had 4,150 edits in tables and 784 in the form. Both
editors always had the same text, and the forms and tables that were kept through the edits looked
the same as new ones.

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
| The editor and its parser, JavaScript | 89 | 19 |
| `editor.wasm` | – | 156 |
| Total | 177 | 264 |

`editor.wasm` also has Mermaid and JSON, so a page that uses those with Textify loads it once.

## Not checked

- Phones, tablets, Firefox, screen readers, and typing with an input method.
- A visible browser window. The checks above ran without one.
