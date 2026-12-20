# Build and verification

- [x] Reproduce the three examples from #42 on the merged mindmap code
  and compare with Mermaid 11.17.2 under Node and jsdom.
- [x] Test hierarchy, comment widths and continued constructs. Break
  and repair directive boundaries in standalone and fenced edit streams.
- [x] Recognize directives in the Mermaid lexer, keep the existing wire
  number and document the recovery boundary.
- [x] Check the workspace, Wasm behavior and memory use.

## Verification

The examples failed before the fix. The focused tests pass with
`cargo test --locked -p textify-mermaid -p textify-markdown --no-fail-fast -- a_directive settings_`.
They cover the three examples in #42, adjacent directives and a setting
containing `"X) [Y"` inside a quoted label, icon or Gantt description.

- `moon check --all` passed all 51 tasks.
- `cargo +1.88 test --workspace --exclude textify-yrs --locked` passed.
- The Wasm editor matched fresh text and diagnostics for 128 edits.
  In eight diagrams, remove and restore the opening brace and final
  percent sign, standalone and fenced, in shared and owned storage.
  The cases above include two adjacent directives. The eighth case
  has a single-line `%%{init: {}}%%` between a topic and its child.
- `moon run benchmarks:run -- --fixture Mermaid --rounds 12` measured
  the same live heap after opening as before the change, 1.386 MiB
  native and 0.902 MiB in Wasm.
