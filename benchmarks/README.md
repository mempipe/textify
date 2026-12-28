# Benchmarks

These measure the Textify editor natively and in WebAssembly: how long it takes to open, read and edit a document, and how much memory that uses.

Recorded results are in [`results/`](results).

## Run them

[Set up a clone](../README.md#set-up-a-clone), then:

```bash
moon run benchmarks:run
```

This builds everything and prints a report. The measuring itself takes about 15 seconds on an Apple M4 Pro. Use a quiet machine on mains power.

Raw samples go to `target/textify-bench/current.json`, which Git ignores. To print the report again:

```bash
moon run benchmarks:report -- target/textify-bench/current.json
```

Options go after `--`:

- `--fixture "JSON pretty"` measures one document. Repeat it for more.
- `--rounds 12` repeats the timings more often. The default is 3.
- `--heap-only` skips the timings.
- `--out path.json` saves the raw samples somewhere else.

Benchmarks never run as part of `moon check` or CI. Those only lint the code and check that the documents haven't changed.

## Compare two builds

This times two builds of the editor module side by side, in Mermaid, JSON, Markdown and YAML. It takes turns, so it finds smaller differences than two separate runs:

```bash
node benchmarks/builds.mjs path/to/another/editor.wasm
```

## Edits that break JSON

The documents above are valid, so they hide Textify's slowest edits. This measures those:

```bash
moon run benchmarks:recovery
moon run benchmarks:recovery -- --lezer
```

It deletes one character from the middle of a JSON document, types a letter there, types one in the last record, and puts the character back. It does this for a comma, a colon, a quote and several brackets, in 100, 1,000 and 10,000 records of `JSON pretty`. The records are in one top-level array. Some rows use other text:

- **A nested record** is inside two objects, `{"r":{"data":[…]}}`.
- **The first `{` around a list** is the outermost one in `{"data":[…]}`.
- **Minified** text has no line breaks, so an open string goes on to the next quote.
- **Unfinished text** stops after the name in the last record, with its brackets still open.

- **The first table is time.** Compare the three sizes to see whether an edit depends on the size of the document.
- **The second table is how much text Textify parses.** It is the same on every run, so a change to it is a change in the engine. About the whole document means the edit wasn't local.
- **The longest error** shows how much text loses its syntax. An editor can't highlight inside it.

`--lezer` runs the same edits through [Lezer](https://lezer.codemirror.net), the parser CodeMirror uses. It downloads fixed versions into `target/`, so Lezer isn't a dependency of the benchmarks. Lezer's times leave out making the new text, and Textify's include it. After each deletion, Textify's tokens are compared with a fresh parse. Lezer's tree is only checked for its length.

[The recorded results](results/2026-12-23-recovery.md) are from 23 December 2026, before and after two fixes.

## Compare with Mermaid

This reads the same sequence diagrams, flowcharts and Gantt charts with Textify and with [Mermaid](https://mermaid.js.org):

```bash
moon run benchmarks:mermaid
```

It installs a fixed version of Mermaid into `target/`, so it isn't a dependency either. The versions of what Mermaid itself depends on aren't fixed. It takes about a minute after that.

- **Mermaid, parser only** is the parser that Mermaid's own editor support uses. It returns a tree and the errors, so compare it with opening and reading the tree.
- **Open, Mermaid** is `mermaid.parse`, which an application calls to check a diagram. It builds no tree when there are no errors, so compare it with opening in Textify.
- Mermaid keeps the results for the last texts it has seen, and returns them at once, such as after an undo. This measures new texts, so each run adds a comment with a new number.
- **Type a letter** includes reading the errors, and in Textify also the tokens around the letter. Mermaid parses the whole text again. Textify's time includes changing the text, and Mermaid's doesn't. The letter is in a message's text, which is the best case for Textify. A keyword that opens a block makes it read the lines below again, so that takes up to as long as opening the diagram.

Both find the same number of messages, links and tasks.

[The recorded results](results/2026-12-29-mermaid.md) are from 29 December 2026. The [ones before them](results/2026-12-28-mermaid.md) are with Mermaid 11.17.2, whose parser was much slower.

## Compare with an older engine

Two older engines are available for comparison. Their source isn't in this repository. You need `Textify-Pages.zip`, the source archive of the 0.5.0 prototype, or a directory extracted from it. Ask a maintainer for it.

```bash
moon run benchmarks:run -- --reference path/to/Textify-Pages.zip
moon run benchmarks:run -- --reference path/to/Textify-Pages.zip --against prototype
```

- **`--against 0.4`** is the default. It compares the current engine with 0.4 in both of its modes: with its own rope (owned storage), and with text shared between the buffer and the syntax. It uses the frozen copy in the archive's `bench/v04`.
- **`--against prototype`** compares it with the 0.5 prototype that this repository was imported from.

Relative paths start at the repository root. The run stops if the archive or its sources don't match the checksums in [`reference.mjs`](reference.mjs). It never writes to your copy.

The current engine's own `owned` mode isn't the 0.4 rope. Don't use it as the old baseline.

## What is measured

| Document | UTF-16 units |
| --- | ---: |
| Mermaid mindmap, 10,000 nodes | 166,916 |
| Markdown with Mermaid fences | 138,900 |
| The same Markdown with Chinese and emoji | 161,400 |
| JSON, 10,000 records, minified | 738,891 |
| The same JSON, indented | 1,438,892 |
| JSON, 10,000 records of about 1 KB | 10,638,891 |
| Mermaid Gantt chart, 100 tasks | 4,331 |
| Mermaid Gantt chart, 1,000 tasks | 45,551 |
| Mermaid Gantt chart, 10,000 tasks | 484,751 |

For each document, in this order:

1. **Open:** parse it and replace the previous document.
2. **First pass:** read it once, 4,096 units at a time.
3. **Same window again:** read the same 4,096 units in the middle.
4. **Overlapping scroll:** read 4,096 units, moving 512 at a time.
5. **Scattered windows:** read 4,096 units, jumping 91,939 at a time.
6. **Short reads:** read 128 units at a time.
7. **Local typing:** insert and delete one unit in the middle.
8. **Distributed edits:** change one unit in each of 512 labels across the document.
9. **Scroll after those edits:** step 4 again.

After steps 7 and 8, outside the timings, the buffer and the text rebuilt from the syntax must both equal the expected text.

The JavaScript slice is timed separately. It includes copying the text out of Wasm and decoding it into a string, and every result is compared with `String.slice`.

The first six documents, and every edit, sample count and check, are the ones from the archive's own benchmark. The Gantt charts are newer, so `--reference` leaves them out. The chart with 100 tasks is shorter than the others:

- It has only 100 labels, so its 512 distributed edits visit each label about five times. Only the first visit changes the text. The others replace an `X` with an `X`, which parses nothing.
- Only 2,112 units follow its middle, so step 3 reads those instead of 4,096.

## Read the numbers

- **p50 and p95** are calculated in each round. The report shows the median of the rounds. Variants take turns going first.
- **Relative times** divide the current engine by the older one. Below 1 is faster.
- **Wasm is built as it is shipped,** with link-time optimization. Results recorded before 27 December 2026 were built without it.
- **The clock ticks every 41 ns on Apple silicon.** For a read that takes 0.13 µs, one tick is a third of the result.
- **Placement in the binary matters.** Building the same source in another directory has moved a p95 by about 25%. Before you call a gap a regression, build both engines again from other directories and see whether it stays with the source.

Memory is reported as four separate things. Don't add them up or compare one with another:

- **Rust heap:** the bytes the engine asked for, above the input text. It leaves out the allocator's own overhead. A separate build counts it, so counting never slows a timed run. These numbers are the same on every run. They cover the core alone. The JavaScript editor also keeps up to 16 KiB in Wasm for copying text out.
- **JS heap:** JavaScript objects, after garbage collection.
- **Resident memory:** what the operating system assigned to the whole process. It varies between runs.
- **Wasm memory capacity:** the size of the module's linear memory. It can grow but never shrinks.

The last three come from a new Node process with one document open in the JavaScript editor.

## How it fits together

- [`crates/tooling/textify-bench`](../crates/tooling/textify-bench) has the measured code and the allocation counter. No other crate depends on it.
- `build.mjs` builds it against an engine, in a package it generates under `target/`.
- `run.mjs` measures, `memory.mjs` measures a new process, and `report.mjs` writes the tables.
- `fixtures.mjs` generates the documents.
- `recovery.mjs` measures edits that break JSON. It only uses the JavaScript package.

To record a new baseline, commit first so that the report names a clean commit. Run the benchmarks, then summarize them in `results/`, named by date. Leave raw samples and built modules out of Git.
