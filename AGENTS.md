# Agent Guide

Instructions for coding agents working in this repository. [README.md](README.md) has the setup steps and the project map.

## The rule that matters most

**An incremental edit must match a fresh parse.** After any edit, the tree, the diagnostics and the text must equal what parsing the new text from scratch gives. A change to a parser, to recovery or to tree reuse needs a test that compares the two over a stream of edits, including edits that break the syntax and repair it. `crates/languages/textify-json/tests/edits.rs` shows how.

## Boundaries

[docs/architecture.md](docs/architecture.md) describes the groups in `crates/` and where a new crate goes. The groups are only directories. The crates are the boundaries.

- `textify-syntax` is the generic core. It has no dependencies, and it knows no particular language.
- Each language is its own crate on top of `textify-syntax`.
- No crate in `crates/engine` may depend on a language, an extension or an adapter, except in its tests.
- Don't name a crate `textify`. The name is kept for a possible public entry point.
- `textify-editor` must work without syntax, with `--no-default-features`.
- `textify-session` and `textify-adapter` are separate on purpose. The session edits text in a language chosen at run time. The adapter inspects syntax and has smaller feature variants.
- Only `textify-yrs` may depend on Yrs. `moon run textify-yrs:isolation` checks this. Keep JavaScript and UI dependencies out of every Rust crate.
- In `textify-yrs`, Yrs is the authority and Textify follows it. Write every edit to Yrs first. If the projection can't follow a commit, stop serving it.
- `packages/textify-wasm/src` runs in browsers. It imports nothing from Node.
- `textify-bench` and `benchmarks/` only measure. No other crate or package may depend on them, and no older engine's source belongs in this repository.

## Behavior to preserve

- Positions are UTF-16 code units. Text keeps unpaired surrogates, BOMs and line endings exactly.
- Old snapshots stay valid and unchanged after an edit. New ones share unchanged structure with them.
- Shared and owned storage give the same results.

## Checks

```bash
moon check --all
```

This checks formatting, lints each crate and tests it in debug and release, builds the WebAssembly modules, runs the JavaScript tests and checks that only `textify-yrs` depends on Yrs. It skips tasks whose inputs haven't changed. CI runs the same tasks with `moon ci --force`, which skips nothing.

CI has no checks of its own. To add one, make it a moon task, and both commands will run it.

If a change could affect the minimum Rust version, test with the `rust-version` in `Cargo.toml` too:

```bash
rustup toolchain install 1.88
cargo +1.88 test --workspace --exclude textify-yrs --locked
```

`textify-yrs` declares its own, higher minimum, because Yrs needs it. Don't raise the workspace's to match.

## Benchmarks

`moon run benchmarks:run` is manual. Keep it out of `moon check` and CI.

- Don't change a document, edit, sample count or check. Recorded results would no longer be comparable.
- Time and count allocations in separate builds.
- Compare with 0.4 only through `--reference`. The current `owned` mode is a different engine.

[benchmarks/README.md](benchmarks/README.md) explains how to read the results.

## Build files

- Cargo owns the Rust dependencies, and pnpm owns the JavaScript ones. Commit both lockfiles.
- A project's moon ID is its directory name. Name a crate's directory after its package, and put it in one of the groups in `crates/`.
- `packages/textify-wasm/build.mjs` is the only way the WebAssembly modules are built. Never commit its output.
- moon replays a cached result unless an input changed. Add any new file a task reads to its inputs.
- CI caches downloads only. Never cache `target/`, `dist/` or `.moon/cache` there.

## Commits

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/), with a crate or package name as the scope.
