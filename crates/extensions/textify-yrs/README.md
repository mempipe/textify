# textify-yrs

Optional plain-text collaboration for Textify, through [Yrs](https://docs.rs/yrs/0.28.2/yrs/).

**Yrs is the authority.** It holds the shared text and decides how concurrent edits merge. Textify holds a projection of that text for the editor, with positions and syntax that update incrementally.

A `Replica` owns one Yrs document with one plain-text root. Every replica of a document must use the same root key.

```rust
use textify_editor::Change;
use textify_json::{Document, Json};
use textify_yrs::Replica;

let mut a = Replica::<Document>::new(Json, "source");
let mut b = Replica::<Document>::new(Json, "source");

let text: Vec<u16> =
    r#"{"name":"Mempipe 🙂"}"#.encode_utf16().collect();
let (update, _) =
    a.local(0, &[Change::new(0..0, &text)]).unwrap();
b.remote(&update).unwrap();

assert_eq!(a.materialize(), b.materialize());
let snapshot = b.snapshot().unwrap();
assert!(snapshot.syntax().diagnostics().is_empty());
```

## How edits flow

**Local edits** go through `local`, with the version of the snapshot they were made on.

1. The bridge checks the version, the ranges and the Unicode boundaries. A rejected edit changes nothing.
2. It writes the edit to Yrs in one transaction.
3. It advances the projection from what Yrs reports.
4. It returns an update to send to peers, and a position map.

Don't also apply the edit to a Textify snapshot of your own. It would count twice.

**Remote updates** go through `remote`. Yrs merges them first, then the bridge turns the visible result into Textify changes. `remote` never returns an update, so nothing is echoed back to peers.

Updates can arrive twice or out of order. One that changes nothing visible gives no map, or a map with no spans.

To start a new peer, pass another replica's `full_update` to `remote`. Don't insert the same starting text on each peer. Yrs would treat each copy as a separate edit.

## Positions

Offsets are UTF-16 code units, as in the rest of Textify.

Yrs stores only valid Unicode, so the bridge is stricter than a standalone Textify editor. `local` rejects an offset inside a surrogate pair, and text with an unpaired surrogate.

There are two ways to follow a position:

- **A position map lasts for one revision.** `local` and `remote` return one for the change they made. Use it to move a caret or redraw a view.
- **A Yrs anchor is durable.** A [`StickyIndex`](https://docs.rs/yrs/0.28.2/yrs/struct.StickyIndex.html) marks a place in the shared text and survives any number of updates, in any order. Use one for a comment or anything you store.

`Replica` doesn't expose its Yrs document, so it can't create anchors itself. A host that needs them today can keep a Yrs document of its own and give it the same updates. `anchors_outlive_position_maps` in `tests/convergence.rs` shows how.

## When the projection can't follow

Yrs commits an update before Textify sees it. If the projection then can't advance, the replica stops serving its snapshot instead of showing stale text. `snapshot`, `local` and `remote` return `Error::Projection` from then on.

The call that failed says why:

- **`UnsupportedContent`**: a peer added formatting or an embedded object.
- **`InvalidUnicode`**: a peer split a surrogate pair, such as half an emoji. Yrs replaces each half left behind with U+FFFD.
- **`Projection`**: the syntax projection refused the change.

The edit isn't lost. `materialize` and `full_update` still return what Yrs holds. If the failure came from `local`, peers haven't received that edit, so send them `full_update`.

To recover, pass `full_update` to a new replica. This works for a split pair. It can't work while the document holds unsupported content.

An update that can't be decoded, or an edit that `local` rejects, does no harm. The replica stays usable.

## Limits

- Plain text only. Rich text isn't supported.
- Replicas can converge on text that isn't valid JSON or Mermaid. The diagnostics say so.
- Your host provides transport, storage, presence and undo.
- `Replica` has no JavaScript API, and the `@mempipe/textify` package doesn't include it.

## Toolchain

This crate needs Rust 1.95, because Yrs 0.28.2 does. The other Textify crates support 1.88 and don't depend on this one. Yrs is pinned to the exact version the tests ran against.

## Try it

Run the tests:

```bash
moon run textify-yrs:test
```

Time edits passing between two replicas in one process, as CSV:

```bash
cargo run --release -p textify-yrs --example latency
```
