# Build and verification

- [x] Tests that fail on the old engine: editing every bracket of a record,
  typing in an open string, typing at the end of unfinished text, and edits
  around 128 errors. `cargo test -p textify-json` limits the text they parse at
  100, 1,000 and 10,000 records, and compares every result with a fresh parse.
- [x] The engine and the JSON grammar.
  `cargo test -p textify-syntax` covers the retry and the refilled list with a
  grammar that isn't JSON.
- [x] A temporary fuzzer compared 7.5 million edits to short broken documents,
  and 1.5 million around 128 errors, with a fresh parse. It found no
  difference.
- [x] Broken documents. `moon run benchmarks:recovery -- --lezer`, recorded in
  [the results](../../../benchmarks/results/2026-12-23-recovery.md).
- [x] Valid documents. `moon run benchmarks:run` on `JSON pretty` and
  `JSON minified`, before and after: the same memory, and times within the
  spread between runs. Modules with JSON grow by 3 to 5 KB, up to 3.5%.
- [x] `moon check --all`, and the tests on Rust 1.88.
