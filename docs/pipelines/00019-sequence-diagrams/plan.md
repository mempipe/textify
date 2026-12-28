# Plan

1. Read a sequence diagram's lines as Mermaid's lexer does. Done, in `sequence.rs`.
2. Nest blocks in the tree (D1), within two bytes of state (D2). Done.
3. Number the new kinds in the session, the adapter and JavaScript. Done.
4. Compare random diagrams with Mermaid. Done.
5. Compare its speed with Mermaid's parser. Done, in `benchmarks/mermaid.mjs`.
6. Update the README, the changelog and the CodeMirror example's colors. Done.

## Verified

- **What each statement reads as, the errors and the tree:**
  `cargo test -p textify-mermaid --test sequence`.
- **An edited diagram matches a fresh one**, alone and in a fence:
  `cargo test -p textify-mermaid --test edits` and `cargo test -p textify-markdown`.
- **A diagram reads the same in a fence**, and a line's state is still four bytes:
  `cargo test -p textify-markdown --test mermaid`.
- **JavaScript gives the same answers as Rust:** `moon run textify-wasm:test`.
- **Mermaid 11.17.2 agrees.** On 53,000 random diagrams of one to four statements, both
  accept or both reject, and find the same messages and participants, except where the
  README says they differ. Mermaid accepts about 6,300 of them. This was done once, and no
  test keeps it. Diagrams that Mermaid rejects for their meaning were left out.
- **Each message is in the right branch**, in 30,000 random diagrams with blocks that open and
  close anywhere on a line, alone and in a quoted fence. This was done once too.
- **Diagrams in lists and quotes:** 180,000 random notes without a sequence diagram have the
  same tree, tokens and errors as on `main`. After each of a million random edits, a note
  with one matches a fresh parse. This was done once too.
- **Other documents:** 15,017 Markdown and Mermaid files have the same tree and errors as
  on `main`, apart from those with a sequence diagram.
- **Speed, memory and size:** the results are in
  [#110](https://github.com/mempipe/textify/pull/110).

- **Colors and errors in CodeMirror** were looked at in Chrome, on a page that uses the
  example's `textify.mjs`. The example's own page wasn't opened.
