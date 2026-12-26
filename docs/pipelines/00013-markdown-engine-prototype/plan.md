# Plan

1. Read blocks, inline syntax and the tree of a range in the engine. Done.
2. Compare the engine with Lezer, and stop there if it is far too slow. Done. It
   wasn't.
3. Keep older versions readable from JavaScript, and show Markdown in CodeMirror.
   Done.
4. Measure CodeMirror, the other languages and memory. Done.
5. Write the findings in #80, and the decisions in [spec.md](spec.md). Done.

## Verified

- An edited document matches a fresh one: `cargo test -p textify-markdown`, in
  `tests/blocks.rs`.
- Every check in the repository: `moon check --all`.
- The minimum Rust version: `cargo +1.88 test --workspace --exclude textify-yrs --locked`.
- Undo, redo and a state that is never shown: `moon run codemirror:test`. Typing,
  undo and redo were also tried by hand in Chrome.
- The measurements: [#80](https://github.com/mempipe/textify/issues/80) names the
  script for each.

## Only read, not tested

- Where Textify and Lezer differ, that Textify is the one that follows CommonMark.
  The official CommonMark examples weren't run.
