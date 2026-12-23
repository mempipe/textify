# Build and verification

- [x] Tests that fail on the old engine: editing every bracket of a record,
  the outermost brackets and the text around them, typing in an open string and
  at the end of unfinished text, and edits around 128 errors. `cargo test -p
  textify-json` limits the text they parse at 100, 1,000 and 10,000 records,
  and compares every result with a fresh parse.
- [x] No single wrong character makes an error longer than 11 units.
  `one_mistake_covers_little` tries each one in four kinds of document.
- [x] The engine and the JSON grammar. `cargo test -p textify-syntax` covers
  the same contract with two grammars that aren't JSON.
- [x] A temporary fuzzer compared 7.5 million edits to short broken documents,
  and 0.8 million around 128 errors, with a fresh parse. It found no
  difference.
- [x] Recovery before and after, for every single wrong character at 17,003
  places. The spec has the table.
- [x] Lezer. `moon run benchmarks:recovery -- --lezer`, recorded in
  [the results](../../../benchmarks/results/2026-12-23-recovery.md). A
  temporary script also compared 63 kinds of edit at 10,000 records. Lezer was
  faster in two: a quote that nothing ends, and deleting half of the document,
  where the time goes into freeing memory.
- [x] Valid documents. `moon run benchmarks:run` on `JSON pretty` and
  `JSON minified`, before and after. The spec lists what costs more.
- [x] `moon check --all`, and the tests on Rust 1.88.
