# Build and verification

- [x] Tests that fail on the old parser: deleted commas and colons, a missing
  or extra bracket in four kinds of document, and text after the outermost
  value.
- [x] Skip unmatched brackets, and recover an item before refusing it.
  `cargo test -p textify-json` compares every edit with a fresh parse and
  limits the work at 100, 1,000 and 10,000 records. A temporary fuzzer also
  compared 7.5 million edits to short broken documents and found no
  difference.
- [x] Valid documents. `moon run benchmarks:run` on `JSON pretty` and
  `JSON minified`, before and after: the same memory, and times within the
  spread between runs. Each module with JSON grows by 1,225 bytes.
