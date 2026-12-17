# Textify

Textify is a Rust text engine for building editors that keep text and syntax in sync as you type.

> **Early project.** The implementation has not landed in this repository yet. This README describes the incoming 0.5.0 prototype, and details may change.

## How it works

Say your editor shows this Mermaid mindmap as a diagram:

```text
mindmap
  root((Launch))
    Docs
    Demo
```

A user renames the `Docs` node to `Guides`.

1. Your editor, the host, submits a text replacement: `Docs` becomes `Guides`.
2. Textify updates the syntax snapshot and maps the selection. A caret in `Demo` stays in `Demo`, even though the text before it grew.
3. The host redraws the affected view.

The plain text remains the source of truth. The diagram is a view of it.

## What's in the 0.5.0 prototype

- **Persistent text snapshots:** an edit produces a new snapshot and leaves earlier ones intact.
- **Atomic transactions:** the changes in a transaction apply together or not at all.
- **UTF-16 position mapping:** carets and selections carry across edits, in the units JavaScript strings use.
- **Shared text storage:** text can be shared instead of copied.
- **Incremental syntax:** syntax updates follow text edits, with support for JSON and subsets of Markdown and Mermaid.
- **Native Rust and WebAssembly:** the engine targets both.

## What the host handles

Textify handles text and syntax. Your editor handles:

- **Rendering:** drawing text, diagrams and selections.
- **Input:** keyboard, pointer, clipboard and IME.
- **Collaboration:** syncing edits between people.

Yrs integration is optional and separate from the core. You don't need it to use Textify.

## License

[MIT](LICENSE)
