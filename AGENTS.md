# Agent Guide

Instructions for coding agents working in this repository. [README.md](README.md) has the setup steps and the project map.

## The rule that matters most

**An incremental edit must match a fresh parse.** After any edit, the tree, the diagnostics and the text must equal what parsing the new text from scratch gives. A change to a parser, to recovery or to tree reuse needs a test that compares the two over a stream of edits, including edits that break the syntax and repair it. `crates/textify-json/tests/edits.rs` shows how.

## Boundaries

- `textify` is the generic core. It has no dependencies, and it knows no particular language.
- Each language is its own crate on top of `textify`.
- `textify-editor` must work without syntax, with `--no-default-features`.
- `textify-session` and `textify-adapter` are separate on purpose. The session edits text in a language chosen at run time. The adapter inspects syntax and has smaller feature variants.
- Keep JavaScript, Yrs and UI dependencies out of the Rust crates.
- `packages/textify-wasm/src` runs in browsers. It imports nothing from Node.

## Behavior to preserve

- Positions are UTF-16 code units. Text keeps unpaired surrogates, BOMs and line endings exactly.
- Old snapshots stay valid and unchanged after an edit. New ones share unchanged structure with them.
- Shared and owned storage give the same results.

## Checks

```bash
moon check --all
```

This checks formatting, lints each crate and tests it in debug and release, builds the WebAssembly modules and runs the JavaScript tests. It skips tasks whose inputs haven't changed. CI runs the same tasks with `moon ci --force`, which skips nothing.

CI has no checks of its own. To add one, make it a moon task, and both commands will run it.

If a change could affect the minimum Rust version, test with the `rust-version` in `Cargo.toml` too:

```bash
rustup toolchain install 1.88
cargo +1.88 test --workspace --locked
```

## Build files

- Cargo owns the Rust dependencies, and pnpm owns the JavaScript ones. Commit both lockfiles.
- A project's moon ID is its directory name. Name a crate's directory after its package.
- `packages/textify-wasm/build.mjs` is the only way the WebAssembly modules are built. Never commit its output.
- moon replays a cached result unless an input changed. Add any new file a task reads to its inputs.
- CI caches downloads only. Never cache `target/`, `dist/` or `.moon/cache` there.

## Commits

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/), with a crate or package name as the scope.
