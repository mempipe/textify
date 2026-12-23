# Build and verification

- [x] Walk the lines or groups that touch a range, in `textify-syntax`.
  `cargo test -p textify-syntax` compares every range with a filtered full
  list, also after edits that break and repair. It counts the blocks and
  pieces looked at: under 250 for 40 units of a 10,000-row document.
  Ignoring the range, or excluding its end, makes these tests fail.
- [x] Answer in one vocabulary for every language, in `textify-session`.
  `cargo test -p textify-session` compares 4,800 random edits with a fresh
  session, in both storage modes.
- [x] Give the same answers from Rust and WebAssembly. Both check the files
  in `crates/adapters/textify-session/tests/syntax`. They cover every token,
  and every line or group a document can hold.
- [x] Highlight a chart in CodeMirror. Checked in Chrome: the first view,
  typing a repair, an emoji, undo, and scrolling to line 5,000 of 10,000.
- [x] Measure the modules, memory and queries. The pull request has the
  numbers.
- [x] Verify with `moon check --all`, 53 tasks, and
  `cargo +1.88 test --workspace --exclude textify-yrs --locked`, 182 tests.
