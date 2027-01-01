# Architecture

Textify is a set of Rust crates. A host picks the ones it needs, and each works without the crates above it.

The crates are grouped into directories by what they are responsible for. **The directories only help you find things. The crates are the boundaries.** A directory has no manifest, version or API of its own, and everything belongs to one Cargo, pnpm and moon workspace.

## The groups

### Engine

`crates/engine` works with any text and any language.

- **`textify-syntax`**: lexer and language traits, syntax trees, and the text pages they share. It depends on nothing.
- **`textify-editor`**: the text buffer, transactions and position maps. It uses `textify-syntax` through its `syntax` feature, which is on by default, and works on plain text without it.

### Languages

`crates/languages` has one crate per language, each with its own grammar. They build on `textify-syntax` and don't know about the editor.

- **`textify-json`**
- **`textify-markdown`**: CommonMark, with GFM's tables, task lists and strikethrough, footnotes, wiki links, hashtags and mentions. It can parse Mermaid in fenced blocks and YAML in frontmatter, through its optional `mermaid` and `yaml` features.
- **`textify-mermaid`**: can parse YAML in frontmatter, through its optional `yaml` feature.
- **`textify-yaml`**: embedded by the two above. No adapter offers it as a language of its own yet.

A language that embeds another lexes the lines it owns, and hands each other line to the guest's lexer. It keeps the guest's state inside its own, and wraps the guest's tokens and line kinds in its own. Without the feature, it still finds where the guest's text starts and ends, and keeps those lines as written.

### Extensions

`crates/extensions` adds optional capabilities. Nothing else depends on them, so a host that doesn't want one never compiles it.

- **`textify-yrs`**: plain-text collaboration through Yrs. It works with any projection the editor can hold, in any language or none.

### Adapters

`crates/adapters` connects the engine and the languages to an outside environment. Today that is WebAssembly. Adapters may use any engine or language crate.

- **`textify-session`**: edits text in a language chosen at run time, and reads its syntax.
- **`textify-adapter`**: inspects syntax. Its features select languages, for smaller modules.

[`packages/textify-wasm`](../packages/textify-wasm) builds these into modules and wraps them in JavaScript.

### Editors

[`packages/textify-codemirror`](../packages/textify-codemirror) is a Markdown editor for CodeMirror. It uses `textify-wasm` as any application would, and nothing else here uses it. An editor for another UI library is a package of its own.

### Tooling

`crates/tooling` supports development. Nothing that ships depends on it.

- **`textify-bench`**: the code that [`benchmarks/`](../benchmarks/README.md) measures.

### Examples

[`examples`](../examples) shows a host using the JavaScript packages.

## Which crate uses which

| Crate | Uses |
| --- | --- |
| `textify-syntax` | – |
| `textify-editor` | `textify-syntax` (optional) |
| `textify-json` | `textify-syntax` |
| `textify-mermaid` | `textify-syntax`, `textify-yaml` (optional) |
| `textify-markdown` | `textify-syntax`, `textify-mermaid` (optional), `textify-yaml` (optional) |
| `textify-yaml` | `textify-syntax` |
| `textify-yrs` | `textify-editor`, Yrs |
| `textify-session` | engine and all languages |
| `textify-adapter` | `textify-syntax`, languages (optional) |
| `textify-bench` | `textify-editor`, `textify-session` |

Tests may reach further. The editor's tests use the language crates, for example.

## Rules

- The engine never depends on a language, an extension or an adapter.
- A language depends on `textify-syntax`, and on another language only as an option.
- Yrs stays inside `textify-yrs`. `moon run textify-yrs:isolation` checks this.
- JavaScript and UI dependencies stay out of every Rust crate. In `packages/`, only `textify-codemirror` may depend on CodeMirror. `textify-wasm` has no UI dependency.

Only the Yrs rule has its own check. The others are kept by review.

## Adding a crate

Put it in the group that matches its responsibility, in a directory named after the package. Cargo and moon find it there. The directory name becomes its moon project ID.

If another crate uses it, add its path to `[workspace.dependencies]` in the root `Cargo.toml`.

Add a new group only when a real crate fits none of these.

## The name `textify`

No crate is called `textify`. The name is kept for a possible public entry point. The syntax crate had it before 0.5.0 was released.
