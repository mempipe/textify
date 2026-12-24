//! Two peers that edit apart, then exchange updates in awkward ways. After
//! every step the projection must equal a fresh parse of the Yrs text.
use std::ops::Range;
use textify_editor::{Affinity, Change, ChangeSet, Projection};
use textify_json::{Document, Json, Node};
use textify_yrs::{Error, Replica};
use yrs::updates::decoder::Decode;
use yrs::{
    Assoc, Doc, IndexedSequence, OffsetKind, Options, ReadTxn, StateVector, Text, TextRef,
    Transact, Update,
};

type Peer = Replica<Document>;
const KEY: &str = "text";

fn utf(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn peer() -> Peer {
    Peer::new(Json, KEY)
}
fn version(d: &Peer) -> u64 {
    d.snapshot().unwrap().version()
}
fn same_tree(a: &Node, b: &Node) {
    assert_eq!((a.kind(), a.width()), (b.kind(), b.width()));
    assert_eq!(a.text(), b.text());
    assert_eq!(a.child_count(), b.child_count());
    for i in 0..a.child_count() {
        let ((p, x), (q, y)) = (a.child(i).unwrap(), b.child(i).unwrap());
        assert_eq!(p, q);
        same_tree(x, y);
    }
}
fn check(d: &Peer) {
    let snapshot = d.snapshot().unwrap();
    let source = utf(&d.materialize());
    let fresh = Document::new(Json, &source);
    let buffer = snapshot.buffer();
    assert_eq!(buffer.slice(0..buffer.len()).unwrap(), source);
    assert_eq!(snapshot.syntax().green().source(), source);
    assert_eq!(snapshot.syntax().diagnostics(), fresh.diagnostics());
    same_tree(snapshot.syntax().green(), fresh.green());
}
/// A host redraws from the map alone, so the map must account for every change.
fn check_map(before: &str, after: &str, map: Option<&ChangeSet>) {
    let (old, new) = (utf(before), utf(after));
    let Some(map) = map else {
        return assert_eq!(old, new);
    };
    let (mut text, mut end) = (Vec::new(), 0);
    for span in map.spans() {
        text.extend_from_slice(&old[end..span.old.start]);
        text.extend_from_slice(&new[span.new.clone()]);
        end = span.old.end;
    }
    text.extend_from_slice(&old[end..]);
    assert_eq!(text, new);
}
fn edit(d: &mut Peer, changes: &[Change<'_>]) -> Vec<u8> {
    let before = d.materialize();
    let (packet, map) = d.local(version(d), changes).unwrap();
    check_map(&before, &d.materialize(), map.as_ref());
    check(d);
    packet
}
fn receive(d: &mut Peer, packet: &[u8]) -> bool {
    let (before, v) = (d.materialize(), version(d));
    let map = d.remote(packet).unwrap();
    check_map(&before, &d.materialize(), map.as_ref());
    check(d);
    // Changes that cancel out within one update give a map with no spans.
    let changed = map.is_some_and(|map| !map.spans().is_empty());
    assert_eq!(version(d), v + u64::from(changed));
    changed
}
fn pair(source: &str) -> (Peer, Peer) {
    let (mut a, mut b) = (peer(), peer());
    let first = edit(&mut a, &[Change::new(0..0, &utf(source))]);
    receive(&mut b, &first);
    (a, b)
}
/// A Yrs document outside the bridge, such as a browser's.
fn foreign(updates: &[&[u8]]) -> (Doc, TextRef) {
    let doc = Doc::with_options(Options {
        offset_kind: OffsetKind::Utf16,
        ..Default::default()
    });
    let text = doc.get_or_insert_text(KEY);
    for update in updates {
        let update = Update::decode_v1(update).unwrap();
        doc.transact_mut().apply_update(update).unwrap();
    }
    (doc, text)
}

fn encode(doc: &Doc) -> Vec<u8> {
    doc.transact()
        .encode_state_as_update_v1(&StateVector::default())
}

struct Random(u32);
impl Random {
    fn pick(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((u64::from(self.0) * n as u64) >> 32) as usize
    }
    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.pick(i + 1));
        }
    }
}

#[test]
fn concurrent_overlapping_edits_converge() {
    let source = r#"{"a":"🙂🙃","b":[1,2]}"#;
    let quote = source.find('🙂').unwrap();
    // Each pair of ranges is replaced at the same time. Offsets are UTF-16.
    for (left, right) in [
        (quote..quote, quote..quote),
        (quote..quote + 2, quote..quote + 2),
        (quote..quote + 4, quote + 2..quote + 4),
        (quote - 1..quote + 5, quote + 2..quote + 2),
        (0..1, 0..utf(source).len()),
    ] {
        for (x, y) in [("👩‍💻", "猫"), ("\"", "}"), ("", "🙃"), ("", "")] {
            let (mut a, mut b) = pair(source);
            let from_a = edit(&mut a, &[Change::new(left.clone(), &utf(x))]);
            let from_b = edit(&mut b, &[Change::new(right.clone(), &utf(y))]);
            receive(&mut b, &from_a);
            receive(&mut a, &from_b);
            assert_eq!(a.materialize(), b.materialize());
            assert!(!receive(&mut a, &from_b));
            assert!(!receive(&mut b, &from_a));
        }
    }
}

#[test]
fn shuffled_and_repeated_packets_converge() {
    let pieces = [
        "🙂",
        "👩‍💻",
        "猫",
        "\u{301}",
        "\"",
        "{",
        "}",
        "[",
        "]",
        ",",
        ":",
        "\\",
        "\r\n",
        "1",
        "null",
        "",
    ];
    let mut random = Random(7);
    let mut malformed = 0;
    for _ in 0..40 {
        let (mut a, mut b) = pair(r#"{"name":"Mempipe 🙂","items":[1,true,null]}"#);
        for _ in 0..4 {
            let mut outbox = [Vec::new(), Vec::new()];
            for (d, sent) in [&mut a, &mut b].into_iter().zip(&mut outbox) {
                for _ in 0..1 + random.pick(6) {
                    let text = d.materialize();
                    let mut stops = vec![0];
                    stops.extend(text.chars().scan(0, |p, c| {
                        *p += c.len_utf16();
                        Some(*p)
                    }));
                    let mut at = [0; 4].map(|_| stops[random.pick(stops.len())]);
                    at.sort();
                    let inserts = [0; 2].map(|_| utf(pieces[random.pick(pieces.len())]));
                    let changes = [
                        Change::new(at[0]..at[1].min(at[0] + 8), &inserts[0]),
                        Change::new(at[2]..at[3].min(at[2] + 8), &inserts[1]),
                    ];
                    // Clamping can land inside a pair. Skip what the bridge rejects.
                    let Ok((packet, map)) = d.local(version(d), &changes) else {
                        continue;
                    };
                    check_map(&text, &d.materialize(), map.as_ref());
                    check(d);
                    malformed +=
                        usize::from(!d.snapshot().unwrap().syntax().diagnostics().is_empty());
                    sent.push(packet);
                }
            }
            for (d, sent) in [&mut b, &mut a].into_iter().zip(&mut outbox) {
                let repeats: Vec<_> = sent.iter().step_by(2).cloned().collect();
                sent.extend(repeats);
                random.shuffle(sent);
                for packet in sent {
                    receive(d, packet);
                }
            }
            assert_eq!(a.materialize(), b.materialize());
        }
        let mut late = peer();
        receive(&mut late, &a.full_update());
        assert_eq!(late.materialize(), b.materialize());
    }
    assert!(malformed > 100, "only {malformed} malformed states");
}

#[test]
fn local_edits_apply_once_and_remote_ones_are_not_echoed() {
    let (mut a, mut b) = pair("[1]");
    assert_eq!((version(&a), version(&b)), (1, 1));
    // The receiver holds exactly the sender's operations and adds none.
    assert_eq!(a.full_update(), b.full_update());
    let packet = edit(&mut a, &[Change::new(2..2, &utf(",2"))]);
    assert_eq!(a.materialize(), "[1,2]");
    assert!(!receive(&mut a, &packet));
    assert_eq!(version(&a), 2);
    assert!(receive(&mut b, &packet));
    assert_eq!(a.full_update(), b.full_update());
}

#[test]
fn unreadable_packets_leave_the_replica_usable() {
    let (mut a, mut b) = pair("[1]");
    let packet = edit(&mut a, &[Change::new(1..2, &utf("🙂"))]);
    for end in 0..packet.len() - 1 {
        assert!(matches!(b.remote(&packet[..end]), Err(Error::Decode)));
        check(&b);
    }
    receive(&mut b, &packet);
    assert_eq!(a.materialize(), b.materialize());
}

#[test]
fn split_pairs_from_a_peer_do_not_publish_a_wrong_snapshot() {
    // Offsets into "a🙂b". Yrs replaces the halves of a split pair with U+FFFD.
    for (at, remove, insert) in [(1, 1, ""), (2, 1, ""), (2, 0, "x"), (0, 2, ""), (2, 2, "x")] {
        let (mut a, _) = pair("a🙂b");
        let (doc, text) = foreign(&[&a.full_update()]);
        {
            let mut txn = doc.transact_mut();
            text.remove_range(&mut txn, at, remove);
            text.insert(&mut txn, at, insert);
        }
        let all = encode(&doc);
        assert!(matches!(a.remote(&all), Err(Error::InvalidUnicode)));
        assert!(matches!(a.snapshot(), Err(Error::Projection)));
        assert!(matches!(a.remote(&all), Err(Error::Projection)));
        assert!(a.materialize().contains('\u{fffd}'));

        let mut rebuilt = peer();
        receive(&mut rebuilt, &a.full_update());
        assert_eq!(rebuilt.materialize(), a.materialize());
    }
}

#[test]
fn hidden_splits_from_a_peer_do_not_publish_a_wrong_snapshot() {
    // The peer types inside a pair and deletes it again before sending. Yrs
    // reports no visible change, but the pair is gone.
    for rest in ["", "c"] {
        let (mut a, _) = pair("a🙂b");
        let (doc, text) = foreign(&[&a.full_update()]);
        text.insert(&mut doc.transact_mut(), 2, "x");
        text.remove_range(&mut doc.transact_mut(), 2, 1);
        text.insert(&mut doc.transact_mut(), 4, rest);
        let all = encode(&doc);
        assert!(matches!(a.remote(&all), Err(Error::InvalidUnicode)));
        assert!(matches!(a.snapshot(), Err(Error::Projection)));
        assert_eq!(a.materialize(), format!("a\u{fffd}\u{fffd}b{rest}"));
    }
    // Hidden content is harmless when it leaves every pair whole.
    let (mut a, _) = pair("a🙂b");
    let (doc, text) = foreign(&[&a.full_update()]);
    text.insert(&mut doc.transact_mut(), 3, "x🙃");
    text.remove_range(&mut doc.transact_mut(), 3, 3);
    assert!(!receive(&mut a, &encode(&doc)));
}

/// Text only, and it can't advance past an exclamation mark.
struct Fragile;
impl Projection for Fragile {
    type Language = ();
    fn open(_: (), _: &[u16]) -> Self {
        Self
    }
    fn patch(&self, change: &Change<'_>) -> Option<Self> {
        (!change.insert.contains(&u16::from(b'!'))).then_some(Self)
    }
    fn changed(&self) -> &[Range<usize>] {
        &[]
    }
}

#[test]
fn a_committed_edit_survives_a_failed_projection() {
    let (hello, bang) = (utf("hello"), utf("!"));
    let mut a = Replica::<Fragile>::new((), KEY);
    let mut b = Replica::<Fragile>::new((), KEY);
    let (first, _) = a.local(0, &[Change::new(0..0, &hello)]).unwrap();
    b.remote(&first).unwrap();
    let last_good = a.snapshot().unwrap().clone();

    let bad = [Change::new(5..5, &bang)];
    assert!(matches!(a.local(1, &bad), Err(Error::Projection)));
    assert!(matches!(a.snapshot(), Err(Error::Projection)));
    assert!(matches!(a.local(1, &[]), Err(Error::Projection)));
    assert_eq!(last_good.buffer().len(), 5);

    // Yrs has the edit, so the caller can still share it and start again.
    assert_eq!(a.materialize(), "hello!");
    assert!(matches!(b.remote(&a.full_update()), Err(Error::Projection)));
    assert!(matches!(b.snapshot(), Err(Error::Projection)));
    assert_eq!(b.materialize(), "hello!");
    let mut rebuilt = peer();
    receive(&mut rebuilt, &a.full_update());
    assert_eq!(rebuilt.materialize(), "hello!");
}

#[test]
fn anchors_outlive_position_maps() {
    let (mut a, mut b) = pair(r#"["one","🙂two"]"#);
    let at = a.materialize().encode_utf16().count() - 5;
    let (doc, text) = foreign(&[&a.full_update()]);
    let anchor = text
        .sticky_index(&doc.transact_mut(), at as u32, Assoc::After)
        .unwrap();

    let mut mapped = at;
    let mut packets = Vec::new();
    for (position, insert) in [(0, "🙃"), (3, "x"), (0, "\n")] {
        let insert = utf(insert);
        let changes = [Change::new(position..position, &insert)];
        let (packet, map) = b.local(version(&b), &changes).unwrap();
        // A map covers one revision, so the host must apply every one in order.
        mapped = map.unwrap().map(mapped, Affinity::After).unwrap();
        packets.push(packet);
    }
    // The anchor needs no maps and survives updates that arrive out of order.
    for packet in packets.iter().rev() {
        receive(&mut a, packet);
        let update = Update::decode_v1(packet).unwrap();
        doc.transact_mut().apply_update(update).unwrap();
    }
    let resolved = anchor.get_offset(&doc.transact()).unwrap().index as usize;
    assert_eq!(resolved, mapped);
    let source = utf(&a.materialize());
    assert_eq!(String::from_utf16(&source[resolved..]).unwrap(), "two\"]");
}
