# Plan

1. Read names, paths, quotes, backslashes and values in `inline.rs`. Done. No line stores anything new
   except the list of extensions (D1), so an edit parses as much as before.
2. Give the kinds to the session and to JavaScript, with `mentionExtensions` and `nameOf`. Done.
3. Show them in the Live Preview editor and the example. Done.
4. Compare with `main`. Done.
5. Update the README, the architecture and the changelog. Done.

## Verified

- **Names, values, extensions, and what stays text:** `cargo test -p textify-markdown --test blocks`.
- **An edited document matches a fresh one:** `streams_of_edits` in the same file adds and removes every
  mark of a name, with two known extensions, and with characters of two units. The session's own streams do the same
  without extensions.
- **Rust and WebAssembly agree:** the recorded answers for `notes.md`, and `test/names-test.mjs` in
  `textify-wasm`.
- **The editor:** `moon run textify-codemirror:test`.
- **The official examples:** 642 of 652 pass, as before.
- **Every check in the repository:** `moon check --all`.
- **The minimum Rust version:** `cargo +1.88 test --workspace --exclude textify-yrs --locked`.

These were done once, and no test keeps them:

- **The example in headless Chromium:** the built page shows the three elements, and `@due(*a*)` typed one
  character at a time is an extension from its `(` on.
- **Real files:** 3,200 different Markdown files from npm and Rust packages, read by this and by `main`. Apart
  from the new elements, every tree is the same. 254 of the files have one: 5,682 mentions and 127 hashtags.
- **Text made to be slow:** 400 texts, such as `#“a `, `#a(` and `@a/"b ` repeated. For 8 times the text,
  reading took at most 9.7 times as long, and at most 5.3 ms for 200,000 units.

**Time**, in WebAssembly on a Mac, in notes of 100,000 units, taking turns with `main`. "A screen" is the 3,000
units around the key.

| Note | One key and a screen, median ms | Whole tree, ms |
| --- | --- | --- |
| Ordinary text | 0.070 → 0.069 | 2.01 → 2.02 |
| Text without marks | 0.021 → 0.021 | 0.50 → 0.49 |
| One tag on each line | 0.021 → 0.035 | 0.51 → 0.93 |
| Only tags and mentions | 0.026 → 0.120 | 0.68 → 3.71 |
| Only quotes and values | 0.023 → 0.107 | 0.56 → 3.22 |

`main` reads the last three as plain text, so this is the cost of elements that it doesn't have. Opening a note
takes the same time.

**Memory** for the Markdown benchmark of 138,900 units, from 1.840 to 1.917 MiB natively and from 1.189 to
1.227 MiB in WebAssembly. It has about 9,000 short lines, which is where D1's 8 bytes show most.

**Size:** `editor.wasm` grows from 506,660 to 518,544 bytes.

Not verified: smart quotes on iOS, Android and Windows, and the editor on a phone.
