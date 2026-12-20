# Build and verification

- [x] Reproduce #43 and #44 and apply Mermaid whitespace rules to
  delimiters and comments. All eight new Mermaid edit tests failed against
  the original libraries built from `3c54a22`.
- [x] Derive end errors from the final lexer state. Verified row sharing and
  snapshot isolation with `cargo test -p textify-syntax --test errors`.
- [x] Recover incomplete topics and preserve multiline descriptions and icons.
  Compared the Wasm editor with Mermaid 11.17.2 under Node and jsdom.
  Checked 192 delimiter combinations and 31 cases with empty prefixes,
  quoted attributes or comments. All kept the expected parents without
  diagnostics. Breaking and repairing each case in both storage modes,
  alone and in Markdown, matched fresh parses for 1,784 edits.
- [x] Verify indentation after empty icons, comments after icons and partial
  closers, and ambiguous tag edits. Six regression tests failed on `d9a30ca`.
  All passed after the fix. Nine Wasm edits each reparsed one row. The edits
  and their reversals matched fresh diagnostics in both storage modes,
  alone and in Markdown.
- [x] Verify missing closers before comments, attribute continuations and
  frontmatter edits containing lone CR with `cargo test -p textify-mermaid
  --test edits --test mindmap`. In a separate Wasm outline with 10,000
  topics, changing `x--y` to `x---y` in a value reparsed one row.
- [x] Verify hierarchy, edit streams, sharing, Markdown boundaries and Wasm
  diagnostics with `moon check --all`. All 51 tasks completed.
- [x] Check the workspace minimum with
  `cargo +1.88 test --workspace --exclude textify-yrs --locked`. All 158 tests passed.
- [x] Document the recovery boundaries in the README. Measure the unchanged
  fixture before and after with
  `moon run benchmarks:run -- --fixture Mermaid --rounds 12`.
  [PR #46](https://github.com/mempipe/textify/pull/46) records the timings,
  memory and separate continuation checks. Browser and mobile timings remain unmeasured.
