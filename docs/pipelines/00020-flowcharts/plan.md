# Plan

1. Read a flowchart's lines as Mermaid's lexer does, in `flow.rs`. Done.
2. Share the steps that read a line with `sequence.rs`, and its placement of blocks. Done.
3. Number the new kinds in the session, the adapter and JavaScript. Done.
4. Compare random charts with Mermaid. Done.
5. Add flowcharts to `benchmarks/mermaid.mjs`. Done.
6. Update the README, the changelog and the CodeMirror example's colors. Done.

## Verified

- **What each statement reads as, the errors and the tree:**
  `cargo test -p textify-mermaid --test flow`.
- **An edited flowchart matches a fresh one**, alone and in a fence:
  `cargo test -p textify-mermaid --test edits` and `cargo test -p textify-markdown`.
- **A flowchart reads the same in a fence**, and a line's state is still four bytes:
  `cargo test -p textify-markdown --test mermaid`.
- **JavaScript gives the same answers as Rust:** `moon run textify-wasm:test`.

These were done once, and no test keeps them:

- **Mermaid 11.17.2 agrees.** On tens of thousands of random flowcharts, both accept or both
  reject, and find the same links, link text, subgraphs, labels, shapes and classes, except
  where the README says they differ. Mermaid accepts about half of them. The last 20,000 ran on
  the final code, and 12,000 of them had directives at the ends of lines.
- **Each line is in the right subgraph**, in 30,000 random flowcharts, up to 7 deep.
- **Edits:** after each of 600,000 random edits, the tree matches a fresh parse.
- **Other documents:** 100,000 random notes without a flowchart read the same as on `main`. So
  do 15,030 Markdown and Mermaid files, apart from the 17 with a flowchart.
- **Colors and errors in CodeMirror:** they look right in Chrome, on a test page that uses the
  example's `textify.mjs`. The example's own page wasn't opened with a flowchart.
- **Speed, memory and size:** the results are in
  [#112](https://github.com/mempipe/textify/pull/112).
