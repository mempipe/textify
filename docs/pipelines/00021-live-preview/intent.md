---
status: in-progress
---

# Edit Markdown with Live Preview

## Problem

Textify reads Markdown, but it doesn't give anyone an editor. The CodeMirror example colors
the text and leaves every mark visible. A developer who wants more has to build all of it:

- hiding `**` until the caret touches it
- drawing a table as a table, and an image as an image
- keeping the caret and the scroll position right while lines appear and disappear

An editor that does this already exists outside this repository, built on Lezer. So its
users have a second Markdown parser, with its own additions for wiki links and footnotes.
It also reads some notes differently from Textify.

## Proposed outcome

A developer can add a Markdown editor with Live Preview to a web page, from a package in
this repository. Textify is its only Markdown parser. This is true when:

- **A note opens formatted, and its text never changes because of that.** The Markdown of
  one element shows when the caret or a selection touches it. Some show line by line, such
  as headings and images.
- **These are shown formatted:**
  - headings, emphasis, strikethrough, code, quotes, lists and links
  - tasks, with a checkbox that changes the text
  - tables, with a click that puts the caret in that cell's Markdown
  - images, wiki links, embeds and footnotes
- **Frontmatter and HTML stay visible as text.**
- **`[text]` and `[^1]` are shown as a link and a footnote only when the note defines them.**
  Textify always reads them as such, so the editor looks for the definition. A wiki link to
  a page that doesn't exist is marked as missing.
- **The arrow keys reach hidden lines**, such as the opening line of a code block.
- **Typing helps with Markdown.** Enter continues a list or a quote, and Backspace removes
  its mark. Pasting an address over selected text makes it a link.
- **The application decides what is outside the note.** It finds pages and images, opens
  links and draws embeds. Without it, the editor still works and loads nothing from the
  network.
- **One editor switches between Live Preview and plain Markdown.** The text, selection, undo
  history and scroll position stay.
- **It works in an application that shares its text**, which brings its own undo.
- **It looks right without an application's styles**, in light and dark, and an application
  can change its colors and fonts.
- **The existing editor's tests pass here.** Each one that has to change is listed, with its
  reason. Enter, Backspace and pasting have no tests there, so they get their own.
- **In a note of 5,000 lines, moving the caret and typing take less than 8 ms** at the
  median, and less than 16 ms for 95 of 100. Both are compared with the existing editor, and
  so is the size of what a page downloads.
- **The CodeMirror example shows it**, and it is checked there in a real browser. The README
  says how to use it, and what wasn't checked.

## Affected users and systems

Developers building Markdown editors on CodeMirror. Nothing is published yet.

People who use the existing editor see a change only when its application moves to this one.

## Constraints

- **Start from the existing editor**, and keep how it behaves. Differences that come from
  how Textify reads Markdown are fine when they are listed. For example, frontmatter between
  `+++` lines is read as ordinary Markdown
  ([#91](https://github.com/mempipe/textify/issues/91)).
- **Only the new package may depend on CodeMirror.** Today
  [the architecture](../../architecture.md#rules) keeps UI dependencies out of all of
  `packages/`. This work changes that rule. `textify-wasm` and the Rust crates stay free of
  them.
- **Nothing in it is specific to one application**, in its code, names, messages or styles.
- **The engine gets nothing that only CodeMirror needs.** A native editor should be able to
  use what is added there.
- Leave out new features:
  - editing inside a drawn table
  - drawing Mermaid diagrams, or coloring the code in a fence
  - an editor for frontmatter
  - math
- Leave out phones and tablets.
- Leave out publishing the package, and moving an application to it. Each is a step of its
  own.

## Open questions

None.
