# Plan

1. Try the unusual cases on GitHub, in micromark and in Obsidian. Done.
2. Read a footnote as a third container, beside quotes and items. Done. It needs no
   new state: its indentation is always four columns.
3. Read references. Done. They are found on reading, as links are.
4. Add the kinds to the session and to JavaScript. Done.
5. Update the CodeMirror example and the README. Done.
6. Measure typing and module size against `main`. Done.

## Verified

- **The cases in the intent, on the lines and inside them:**
  `cargo test -p textify-markdown --test blocks`.
- **An edited document matches a fresh one:** the random edits in the same file now
  add and remove `[^`, `]:` and `[^1]: `, and start from a text with nested footnotes,
  a fence in one, and one in a quoted item.
- **The official examples:** `cargo test -p textify-markdown --test commonmark`. The
  list of exceptions is the same.
- **With and without Mermaid and YAML:** the crate's tests in all four builds.
- **Every check in the repository:** `moon check --all`.
- **The minimum Rust version:** `cargo +1.88 test --workspace --exclude textify-yrs --locked`.
- **Text made to be slow:** 31 forms such as `[^` and `[^1](a "`, repeated, each with 6
  endings. For 8 times the text, reading took at most 9.4 times as long, and at most
  9 ms for 100,000 units. This was done once, and no test keeps it.
- **Speed and size:** the results are in
  [#104](https://github.com/mempipe/textify/pull/104).

- **In a browser:** the example's `markdown.mjs` was tried in Chrome in a separate page,
  with footnotes in quotes and items, and while typing. The example's own page wasn't
  opened.
