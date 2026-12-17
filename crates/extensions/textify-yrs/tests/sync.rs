use textify_editor::{Affinity, Change};
use textify_json::{Document, Json};
use textify_yrs::{Error, Replica};
type Peer = Replica<Document>;
fn utf(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn check(d: &Peer) {
    let s = d.snapshot().unwrap();
    let actual = utf(&d.materialize());
    assert!(s.buffer().is_shared());
    assert_eq!(s.buffer().slice(0..s.buffer().len()).unwrap(), actual);
    assert_eq!(s.syntax().green().source(), actual);
    assert_eq!(s.buffer().byte_len(), d.materialize().len());
}
fn insert(d: &mut Peer, pos: usize, s: &str) -> Vec<u8> {
    let version = d.snapshot().unwrap().version();
    let (bytes, map) = d.local(version, &[Change::new(pos..pos, &utf(s))]).unwrap();
    assert_eq!(
        map.unwrap().map(pos, Affinity::After),
        Some(pos + utf(s).len())
    );
    assert_eq!(d.snapshot().unwrap().version(), version + 1);
    check(d);
    bytes
}
#[test]
fn unicode_two_peers_and_replay() {
    let (mut a, mut b) = (Peer::new(Json, "text"), Peer::new(Json, "text"));
    let initial = insert(&mut a, 0, r#"{"x":"你好🙂","z":1}"#);
    b.remote(&initial).unwrap();
    check(&b);
    assert_eq!(b.snapshot().unwrap().version(), 1);
    let aa = insert(&mut a, 10, "!");
    let bb = insert(&mut b, 10, "猫");
    b.remote(&aa).unwrap();
    a.remote(&bb).unwrap();
    check(&a);
    check(&b);
    assert_eq!(a.materialize(), b.materialize());
    assert!(a.snapshot().unwrap().syntax().diagnostics().is_empty());
    let v = a.snapshot().unwrap().version();
    assert!(a.remote(&bb).unwrap().is_none());
    assert_eq!(a.snapshot().unwrap().version(), v);
    let mut c = Peer::new(Json, "text");
    c.remote(&a.full_update()).unwrap();
    check(&c);
    assert_eq!(c.materialize(), a.materialize())
}
#[test]
fn batched_replacement_error_and_repair() {
    let (mut a, mut b) = (Peer::new(Json, "text"), Peer::new(Json, "text"));
    let initial = insert(&mut a, 0, r#"{"a":1,"b":2}"#);
    b.remote(&initial).unwrap();
    let edits = [Change::new(5..6, &[]), Change::new(11..12, &[52, 50])];
    let (packet, map) = a.local(1, &edits).unwrap();
    assert_eq!(map.unwrap().spans().len(), 2);
    b.remote(&packet).unwrap();
    assert_eq!(a.materialize(), r#"{"a":,"b":42}"#);
    assert_eq!(b.snapshot().unwrap().syntax().diagnostics().len(), 1);
    let repair = insert(&mut b, 5, "null");
    a.remote(&repair).unwrap();
    check(&a);
    check(&b);
    assert_eq!(a.materialize(), b.materialize());
    assert!(a.snapshot().unwrap().syntax().diagnostics().is_empty());
}
#[test]
fn reject_invalid_before_writing() {
    let mut d = Peer::new(Json, "text");
    insert(&mut d, 0, "\"🙂\"");
    for c in [Change::new(2..2, &[65]), Change::new(0..0, &[0xd800])] {
        assert!(matches!(d.local(1, &[c]), Err(Error::InvalidUnicode)))
    }
    assert!(matches!(d.local(0, &[]), Err(Error::Stale)));
    assert!(matches!(
        d.local(1, &[Change::new(0..2, &[]), Change::new(1..2, &[])]),
        Err(Error::InvalidRange)
    ));
    check(&d);
    assert_eq!(d.materialize(), "\"🙂\"")
}
#[test]
fn mixed_edits_converge() {
    let (mut a, mut b) = (Peer::new(Json, "text"), Peer::new(Json, "text"));
    b.remote(&insert(&mut a, 0, "[123]")).unwrap();
    let mut seed = 45123u32;
    let mut pick = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as usize % n
    };
    for _ in 0..500 {
        let mut packets = Vec::new();
        for d in [&mut a, &mut b] {
            let text = d.materialize();
            let indices: Vec<_> = text
                .chars()
                .map(|c| c.len_utf16())
                .scan(0, |p, n| {
                    *p += n;
                    Some(*p)
                })
                .collect();
            let i = pick(indices.len() + 1);
            let from = if i == 0 { 0 } else { indices[i - 1] };
            let to = if i < indices.len() && pick(2) == 1 {
                indices[i]
            } else {
                from
            };
            let ins = utf(["n", "🙂", "1", "猫", "\n", "", ",", "\""][pick(8)]);
            let version = d.snapshot().unwrap().version();
            let (packet, _) = d.local(version, &[Change::new(from..to, &ins)]).unwrap();
            packets.push(packet);
            check(d)
        }
        a.remote(&packets[1]).unwrap();
        b.remote(&packets[0]).unwrap();
        check(&a);
        check(&b);
        assert_eq!(a.materialize(), b.materialize());
    }
}

#[test]
fn out_of_order_dependencies_and_replay() {
    let (mut a, mut b) = (Peer::new(Json, "text"), Peer::new(Json, "text"));
    let first = insert(&mut a, 0, "[");
    let second = insert(&mut a, 1, "12]");
    b.remote(&second).unwrap();
    check(&b);
    b.remote(&first).unwrap();
    check(&b);
    assert_eq!(a.materialize(), b.materialize());
    assert!(b.remote(&second).unwrap().is_none());
}

#[test]
fn unsupported_embeds_do_not_publish_a_stale_snapshot() {
    use yrs::{Doc, ReadTxn, StateVector, Text, Transact};
    let source = Doc::new();
    let t = source.get_or_insert_text("text");
    t.insert_embed(&mut source.transact_mut(), 0, 42_i32);
    let update = source
        .transact()
        .encode_state_as_update_v1(&StateVector::default());
    let mut b = Peer::new(Json, "text");
    assert!(matches!(b.remote(&update), Err(Error::UnsupportedContent)));
    assert!(matches!(b.snapshot(), Err(Error::Projection)));
}
