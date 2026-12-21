# Build and verification

- [x] Reproduce the three examples from #42 on the merged mindmap code
  and compare with Mermaid 11.17.2 under Node and jsdom.
- [x] Test hierarchy, comment widths and continued constructs. Break
  and repair directive boundaries in standalone and fenced edit streams.
- [x] Recognize directives in the Mermaid lexer, keep the existing wire
  number and document the recovery boundary.
- [x] Check ambiguous prefixes, word arguments and split openings against
  Mermaid 11.17.2. Preserve real diagnostics across edits and fences.
- [x] Check the workspace, Wasm behavior and memory use.

## Verification

The examples failed before the fix. The focused tests pass with
`cargo test --locked -p textify-mermaid -p textify-markdown --no-fail-fast -- a_directive settings_ word_argument`.
They cover the three examples in #42, the first explicit closer before
the header, adjacent directives with and without a word argument's closer,
split names and arguments, and settings inside labels, icons and descriptions.

- `moon check --all` passed all 51 tasks.
- `cargo +1.88 test --workspace --exclude textify-yrs --locked` passed.
- The Wasm editor matched fresh text and diagnostics for 648 edits in
  shared and owned storage. Each of 18 replacements ran in six contexts
  standalone, in a closed fence and in an open fence. The replacements
  included a split argument followed by `%%{}` or another directive.
  Mermaid 11.17.2 accepted 103 of the 108 sources. None of those produced
  a diagnostic. Replacing `%%` with `%%{}` above 10,000 topics reparsed one row.
- At `cf6e3fb`, `moon run benchmarks:run -- --fixture Mermaid --rounds 12`
  measured the same live heap after opening as before the change,
  1.386 MiB native and 0.902 MiB in Wasm.
