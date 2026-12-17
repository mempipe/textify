use textify_editor::{Affinity::*, Buffer, Change, ChangeSet, Error, Origin, Snapshot};
#[test]
fn transaction_branches_and_stale_edits() {
    let base = Snapshot::<()>::open((), &[1, 2, 3, 4, 5]);
    let sibling = base.clone();
    let edits = [Change::new(0..1, &[10, 11]), Change::new(3..5, &[])];
    let result = base
        .apply(sibling.transaction(Origin::Remote, &edits))
        .unwrap();
    assert_eq!(result.origin, Origin::Remote);
    assert_eq!(
        result.snapshot.buffer().slice(0..4).unwrap(),
        [10, 11, 2, 3]
    );
    assert_eq!(result.mapping.selection(5, 1), Some((4, 2)));
    assert_eq!(result.mapping.map_back(4, Before), Some(3));
    assert_eq!(result.mapping.map_back(4, After), Some(5));
    assert_eq!(base.buffer().slice(0..5).unwrap(), [1, 2, 3, 4, 5]);
    let other = base
        .apply(base.transaction(Origin::Local, &edits))
        .unwrap()
        .snapshot;
    for s in [&base, &other] {
        assert!(matches!(
            result.snapshot.apply(s.transaction(Origin::Local, &edits)),
            Err(Error::Stale)
        ))
    }
    assert!(matches!(
        base.apply(base.transaction(
            Origin::Local,
            &[Change::new(1..2, &[]), Change::new(1..3, &[])]
        )),
        Err(Error::Overlap)
    ));
    assert!(matches!(
        base.apply(base.transaction(
            Origin::Local,
            &[Change::new(0..1, &[]), Change::new(2..8, &[])]
        )),
        Err(Error::Range)
    ));
    assert_eq!(base.version(), 0)
}
#[test]
fn edge_affinity_and_deleted_ranges() {
    let m = ChangeSet::new(
        12,
        &[
            Change::new(2..2, &[1, 2]),
            Change::new(2..2, &[3]),
            Change::new(2..5, &[4]),
            Change::new(5..7, &[]),
        ],
    )
    .unwrap();
    assert_eq!(m.new_len(), 11);
    assert_eq!(m.map(2, Before), Some(2));
    assert_eq!(m.map(2, After), Some(5));
    assert_eq!(m.map(3, Before), Some(5));
    assert_eq!(m.map(3, After), Some(6));
    assert_eq!(m.map(5, Before), Some(6));
    assert_eq!(m.map_back(6, Before), Some(5));
    assert_eq!(m.map_back(6, After), Some(7));
    assert_eq!(m.map(13, After), None);
    assert_eq!(m.map_back(12, Before), None);
}
#[test]
fn coordinates_and_streaming() {
    let b = Buffer::default();
    assert_eq!(b.line_col(0), Some((0, 0)));
    let src: Vec<_> = "\r\n🙂你好\ne\u{301}\n"
        .repeat(300)
        .encode_utf16()
        .collect();
    let b = b.edit(0..0, &src).unwrap();
    let mut out = vec![];
    b.chunks(1..src.len() - 1, |c| c.append_to(&mut out))
        .unwrap();
    assert_eq!(out, src[1..src.len() - 1]);
    assert_eq!(b.line_count(), 901);
    assert_eq!(b.offset(0, 2), None);
    assert_eq!(b.line_col(src.len()), Some((900, 0)));
    for p in 0..=src.len() {
        let (line, col) = b.line_col(p).unwrap();
        assert_eq!(b.offset(line, col), Some(p));
        if let Some(v) = b.to_byte(p) {
            assert_eq!(b.to_utf16(v), Some(p))
        }
    }
}
#[cfg(feature = "syntax")]
#[test]
fn syntax_and_text_agree_after_batches() {
    let source: Vec<_> = r#"{"x":1,"y":2}"#.encode_utf16().collect();
    let doc = Snapshot::<textify_json::Document>::open(textify_json::Json, &source);
    let edits = [Change::new(5..6, &[]), Change::new(11..12, &[52, 50])];
    let bad = doc
        .apply(doc.transaction(Origin::Local, &edits))
        .unwrap()
        .snapshot;
    assert!(!bad.syntax().diagnostics().is_empty());
    let fixed = bad
        .apply(bad.transaction(Origin::Undo, &[Change::new(5..5, &[49])]))
        .unwrap()
        .snapshot;
    assert!(fixed.syntax().diagnostics().is_empty());
    assert_eq!(
        fixed.syntax().green().source(),
        fixed.buffer().slice(0..14).unwrap()
    );
    assert_eq!(doc.syntax().green().source(), source);
    fn lines<L: textify_syntax::Language>(lang: L)
    where
        textify_syntax::Document<L>: Send + Sync + 'static,
    {
        let x = Snapshot::<textify_syntax::Document<L>>::open(lang, &[65, 10, 66, 10]);
        let u = x
            .apply(x.transaction(
                Origin::Remote,
                &[Change::new(0..0, &[67, 10]), Change::new(2..3, &[68])],
            ))
            .unwrap();
        let d = u.snapshot.syntax();
        let bytes: Vec<_> = (0..d.line_count())
            .flat_map(|i| d.line(i).unwrap().1.source.clone().into_vec())
            .collect();
        assert_eq!(bytes, u.snapshot.buffer().slice(0..6).unwrap());
    }
    lines(textify_mermaid::Mermaid);
    lines(textify_markdown::Markdown);
}
