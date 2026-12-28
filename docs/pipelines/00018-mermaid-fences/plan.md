# Plan

1. Look up which fences GitHub and Obsidian draw. Done. The intent has the results.
2. Read a diagram in any fence whose first word is `mermaid`, and close it as code is
   closed (D1). Done. The change is in `block.rs`.
3. Keep each line's state as small as on `main` (D2). Done.
4. Update the kinds in JavaScript, the CodeMirror example, the README and the changelog.
   Done.
5. Compare with `main`. Done.

## Verified

- **Which fences hold a diagram, their tokens, and how they close**, also in a quote, an
  item and a footnote: `cargo test -p textify-markdown --test mermaid`. The same file
  checks that a diagram in ` ```mermaid ` and in `~~~~ mermaid a b` reads as it does alone,
  errors included.
- **An edited document matches a fresh one:** `cargo test -p textify-markdown`. The random
  edits in `edits.rs` and `blocks.rs` now start from the new forms too, and add and remove
  `~`, `` ` ``, `mermaid` and `~~~ mermaid a`.
- **Every check in the repository:** `moon check --all`.
- **The minimum Rust version:** `cargo +1.88 test --workspace --exclude textify-yrs --locked`.
- **Real files:** 21,328 Markdown files, with 128 diagrams, have the same tree and errors
  as on `main`, except that `MermaidFence` is now a `CodeFence` and an `Info`. This was
  done once, and no test keeps it. The intent's 21,352 files and 129 diagrams are a separate
  count, which also took files that end in `.markdown`.
- **Speed, memory and size:** the results are in
  [#108](https://github.com/mempipe/textify/pull/108).

Not verified: the CodeMirror example wasn't looked at in a browser. Its tests pass.
