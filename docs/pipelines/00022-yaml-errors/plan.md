# Plan

1. Compare Textify with the three parsers on real files and on random mistakes. Done.
2. Read what #21 and #101 list, and text in quotes over several lines. Done.
3. Remember the open columns, and report the mistakes in the intent's table. Done.
4. Report them in Markdown and Mermaid, also when the frontmatter ends. Done.
5. Name the errors in JavaScript, and follow them in the editor's form. Done.
6. Compare time, memory and size with `main`. Done.
7. Update the README and the changelog. Done.

## Verified

- **Each mistake has its kind and range, and hides no other:**
  `cargo test -p textify-yaml --test syntax`.
- **Valid YAML has no errors, and #21 and #101 are read as `saphyr-parser` reads them:**
  `cargo test -p textify-yaml --test reference`. It also makes 40,000 random typos, and checks
  that `saphyr-parser` rejects each text with an error. It leaves out missing quotes and
  brackets, and tabs.
- **An edited document matches a fresh one, errors included:** the `edits` tests of
  `textify-yaml`, `textify-markdown` and `textify-mermaid`, with frontmatter that has mistakes.
- **Both languages report what YAML alone reports, and the text below is read the same:**
  the `frontmatter` tests of `textify-markdown` and `textify-mermaid`.
- **An edit outside the frontmatter doesn't parse it again:** `cargo test -p textify-markdown
  --test edits`, which counts the lines that an edit parses.
- **Rust and WebAssembly agree:** `mistakes.md` and `mistakes.mmd` in `textify-session` have
  recorded answers that both check.
- **The editor's form:** `moon run textify-codemirror:test`.

These were done once, and no test keeps them. The parsers were `saphyr-parser` 0.4.1,
`js-yaml` 4.3.2 and `yaml` 2.9.0.

**Real files:** 5,284 different frontmatter blocks and 2,034 YAML files from one machine.

| | Accepted by all three | Errors in them | Rejected by all three | Reported |
| --- | --- | --- | --- | --- |
| Frontmatter | 5,280 | 0 | 4 | 4 |
| YAML files | 1,957 | 0 | 74 | 71 |

Only `js-yaml` rejects the other three files, and Textify reports nothing in them. The three that
it misses are Helm templates, which aren't YAML until they are filled in.

**Random typos:** 100,000 edits of one or a few characters in those files. All three parsers
rejected 18,308 of the texts, and Textify reports 17,451 of these. Of the other 81,692, it reports
an error in 45 that one or two of the parsers accept. D1 and D5 explain nearly all of them. None
of the texts that all three accept has an error.

**Random text:** 54,974 documents made of pieces of YAML. All three rejected 48,310, and Textify
reports 42,391 of these. It reports an error in 13 others, which one parser or two accept.

**Random brackets:** 37,853 texts with quotes, tags, anchors and tabs inside brackets. All three accepted
3,270, and Textify reports no error in these. It has errors in 458 that one parser or two accept. The
ones we looked at are all from D1.

**Time**, in WebAssembly on a Mac, with `node benchmarks/builds.mjs`. Both orders of the builds were run.

| | `main` | This |
| --- | --- | --- |
| Open 4,000 lines of frontmatter | 1.56 ms | 1.74 ms |
| One key in it | 0.0019 ms | 0.0020 ms |

That is 0.04 µs for each line of frontmatter. Markdown and Mermaid without frontmatter take the
same time as on `main`, within the noise.

**Memory** of the WebAssembly module with one document open, in bytes.

| | Lines | `main` | This | |
| --- | --- | --- | --- | --- |
| The benchmark's mindmap | 10,003 | 2,555,904 | 2,621,440 | +2.6% |
| The benchmark's note | 10,001 | 2,752,512 | 2,818,048 | +2.4% |
| Frontmatter | 20,004 | 6,291,456 | 6,488,064 | +3.1% |
| A note of short lines | 90,001 | 15,466,496 | 16,187,392 | +4.7% |
| A mindmap | 60,003 | 9,633,792 | 10,092,544 | +4.8% |

**Module size**, in bytes, and with gzip:

| | `main` | This |
| --- | --- | --- |
| `editor` | 490,816 (155,644) | 506,660 (160,712) |
| `syntax` | 276,545 (90,080) | 290,543 (94,707) |
| `lines` | 194,541 (64,090) | 208,551 (68,453) |
| `json` | 111,116 (37,416) | 111,116 (37,416) |

**The editor in Chrome**, with the example of `textify-codemirror`: the form around properties with
mistakes in light, dark and a narrow window, editing and removing the ones next to them, and
the errors in a Mermaid diagram's frontmatter.
