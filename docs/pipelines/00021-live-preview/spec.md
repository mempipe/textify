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

### D6 — Where it differs from the existing editor

Proposed: awaiting operator approval.

These follow from how Textify reads Markdown:

- **A wiki link wins inside a link's text.** `[see [[A]]](address)` is a wiki link and text.
- **`+++` doesn't open frontmatter** ([#91](https://github.com/mempipe/textify/issues/91)).
- **Some notes are read more correctly:** HTML that starts with a tag of any name, links with
  brackets in their text, and footnotes of more than one paragraph.

These are the editor's own:

- **A click on an empty cell** puts the caret at the end of the cell.
- **An address is pasted as a link** only if it has no spaces.
- **A card for an embedded page** shows the page's text or its path. It said where to open the
  page in the application, which only that application can say.

All the existing tests pass except these four, which had to change:

| Test | Why |
| --- | --- |
| An embed's card shows the page's text | the card's message is gone, as above |
| A resolved embed without text | the same |
| A table with wiki links in its cells: the row with `[see [[A]]](address)` | the wiki link wins |
| A wiki link inside a Markdown link | the same, so it now expects the wiki link |

One line in another test looked at Lezer's own tree, and is gone. Names and comments that named
the application are neutral now.

### D7 — Frontmatter stays text, and has colors

The existing editor shows it like the text of the note. Here its lines have the code font, its
keys are muted, and its marks and comments are faint. The values keep the color of the text,
because they are what people read. The colors are the ones that the style sheet already has.

- Nothing is hidden, so the caret changes nothing in it.
- Links and emphasis inside a value aren't read, as before.
- Folding it, and fields to edit it with, are separate work.
