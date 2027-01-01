# Changelog

## 0.5.0 (unreleased)

The first version in this repository. It was imported from a prototype, and nothing is published yet.

### What's in it

- Text snapshots, atomic transactions and position mapping, with or without syntax.
- Incremental syntax for JSON, Markdown, and Mermaid's mindmaps, Gantt charts, sequence diagrams and flowcharts. A Gantt task that is being typed keeps the fields it has and reports the ones it lacks.
- Incremental syntax for a YAML subset, in `textify-yaml`. Markdown and Mermaid read frontmatter with it, including a Mermaid diagram inside a Markdown fence. The editor session and the WebAssembly modules don't offer YAML as a language of its own yet.
- Errors for mistakes in frontmatter, such as a quote that is never closed or a value that needs quotes. `diagnostics()` lists them with their place. The [README](README.md#yaml-errors) has the kinds, and the mistakes it doesn't report.
- Text pages shared between the buffer and the syntax. Reads are several times faster than with 0.4's shared storage. An open document uses 4 to 16% less memory, except Markdown in WebAssembly, which uses about the same now that it reads frontmatter. These numbers are from before frontmatter had errors, which take 8 bytes more for each line of Markdown and Mermaid in WebAssembly. Most edits take a little longer. The [baseline](benchmarks/results/2026-12-17.md) has the numbers from before frontmatter, including the cases where 0.4's separate rope is still faster.
- All of CommonMark, with GFM's tables, task lists and strikethrough. It also reads footnotes, Obsidian's wiki links and embeds, and [hashtags and mentions](README.md#hashtags-and-mentions) such as `#work/design(3)`. An application can name mentions that take a value, such as `@due(Friday)`. Any other `[text]` is a link. The [README](README.md#markdown) lists the other differences.
- WebAssembly modules with JavaScript wrappers. An editor session gives the tokens and errors in a range, the syntax at a position and the syntax tree, whole or for a range, without a second parser. After an edit it gives the ranges to read again, for applications that keep tokens for the whole text. `openVersions` gives versions of a text that never change.
- A Markdown editor with Live Preview for CodeMirror, in [`textify-codemirror`](packages/textify-codemirror/README.md). The JavaScript package now has type definitions for TypeScript.
- Plain-text collaboration through Yrs, in the optional `textify-yrs` crate.
- The license is now `AGPL-3.0-only`. Earlier commits were released under MIT, and stay available under it.

### Positions are UTF-16

Every position and length counts UTF-16 code units, as JavaScript strings do. An emoji such as 🌎 counts as two.

Textify keeps unpaired surrogates, byte order marks and line endings exactly as they were. Converting a position to UTF-8 bytes counts an unpaired surrogate as U+FFFD, which is three bytes. `textify-yrs` is stricter and rejects unpaired surrogates.

### Moving from 0.4

The `textify` crate is now `textify-syntax`. Depend on the new name, and replace `textify::` with `textify_syntax::` in your code. Only the name changed.

`Line.source` is now a `textify_syntax::Text` instead of a `Box<[u16]>`. This only affects Rust code that names the old type.

- To read it, use it as a `[u16]` slice. `Text` dereferences to one, and implements `AsRef<[u16]>`.
- To own the units, call `line.source.clone().into_vec()`. This copies them.
- Cloning a `Text` shares its page. Keeping even a short one alive keeps the whole page in memory, usually 8,192 units.

A key in JSON is now a `Key` token, not a `String`. Code that looked for `String` to find keys must look for `Key` instead. String values are still `String`.

A line language no longer has a `Parser`. It implements `Lexer` and `Language`.

- In Rust, move `parse` to `Language`, and remove `type Parser` and `parser()`. `parse` takes only the line and its tokens. State that carries over from one line to the next belongs in the lexer.
- In Rust, `Language::place` replaces `Parser::branch`. Return `Place::Opens(level)` for `Some(level)`, and `Place::Stays` for `None`. A language without nesting can leave `place` out.
- In Rust, `Markdown`, `Mermaid` and `Yaml` replace their separate lexer and parser types, such as `MermaidLexer` and `MermaidParser`. For example, call `Mermaid.scan` and `Mermaid.classify`.
- In Rust, `Line::before` and `Line::after` return the lexer's state alone, as a `LexState`. `Checkpoint` and `ParseState` are gone.
- In Rust, `Document::lexed` is gone. Use `rebuilt`, which it would always equal.
- In JavaScript, `stats()` of `openOutline` has no `lexed`. Use `parsed`, which it would always equal.

Markdown has another tree. Quotes, lists, items, paragraphs, tables and what is inside them are elements, and `---` or `===` under text makes it a heading. Code that reads Markdown's lines or names must be checked.

- In JavaScript, `openFencedMarkdown` is gone. `openEditor` reads the diagrams of a note. A fence holds one when the first word after its marks is `mermaid`, in lower case and before a space, a tab or the end of the line. Read any other block yourself. In the tree, its fence is a `Branch`. The language is the first word of the `Info` token, and the text is the `Code` and `Eol` tokens outside the `Fence` elements.
- In Rust, `textify-adapter` has only WebAssembly exports now. Use `textify-syntax` and the language crates. `OutlineWire` and the `measure` feature are gone.
- The modules of `textify-adapter` no longer export `replace_label`, `dump_ptr` and `walk`. Use `openOutline` to edit a label, and `tree()` of `openEditor` to read the whole tree. `outline_stat` and `json_stat` no longer give the width.
- In Rust, `Language::place` also gets the lexer's state after the line.
- In Rust, `Document::visit_tree` takes a range. It gives what overlaps the range or touches it.

A grammar for `textify_syntax::nested` has a new contract. This only affects Rust code that implements `Grammar` itself.

- An edit parses the document from its start, without the list items it doesn't touch. Call `Builder::reuse` wherever an item may start, and tell the engine which children are items with `item`. This replaces `window`, and `restart` is now for single tokens only.
- If two kinds of list read items without errors, and all that is between them, the same way, say so with `alike`. Items can then move from one to the other.
- `DEPTH` replaces `child_depth` and the depth that `parse` and `recover` got.
- `Builder::start` takes the kind of the group, and `finish` doesn't.
- The tokens that `Builder::issue` makes must return true from `TokenKind::is_error`.

### Limitations

- The API may change.
- Each language covers a subset. See [Language limitations](README.md#language-limitations).
- Some edits to broken JSON parse the whole document again. See [Language limitations](README.md#language-limitations).
- Many scattered edits split the shared text into smaller runs, which makes later reads slower.
- Rendering, input and undo are left to the host.
