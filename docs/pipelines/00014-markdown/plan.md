# Plan

1. Bring over the prototype's engine, Markdown, session and JavaScript. Done.
2. Make it one tree (D1). Done. The language names the blocks in a run of text when
   it is read. So a table after other text, and a definition, need nothing more in
   the engine.
3. Add the CommonMark and GFM examples (D2). Done.
4. Read the rest of the grammar. Done.
5. Update the CodeMirror example and the README. Done.
6. Measure against `main` and against the prototype. Done. The results are in
   [#85](https://github.com/mempipe/textify/pull/85).

## Verified

- **The official examples:** `cargo test -p textify-markdown --test commonmark`.
  642 of 652 CommonMark examples pass, and all 12 GFM examples for tables, task
  lists and strikethrough. The test lists the other 10 with a reason: 5 for
  `[text]`, 3 for tabs and 2 for frontmatter.
- **An edited document matches a fresh one**, and the four rules of D1 hold:
  `tests/blocks.rs` in the same crate makes 168,000 random edits. `commonmark.rs`
  also takes out each unit of each example and puts it back.
- **Every check in the repository:** `moon check --all`.
- **The minimum Rust version:** `cargo +1.88 test --workspace --exclude textify-yrs --locked`.
- **Memory:** the same as in the prototype for Mermaid, YAML, JSON and Markdown, in
  `benchmarks/run.mjs --heap-only`. The YAML document was added to it for this only.
- **CodeMirror:** `moon run codemirror:test`. Typing and undo were also tried by
  hand in Chrome.
- **Text made to be slow**, such as 100,000 units of `[a](`: tried once by hand in
  33 forms. The time grew no faster than the text in any of them. No test keeps
  this.
