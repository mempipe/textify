#![cfg(feature = "syntax")]
use textify_editor::{Buffer, Change, Origin, Snapshot};
use textify_json::Json;
use textify_markdown::Markdown;

#[test]
fn exact_same_backing_and_detached_lifetime() {
    let text: Vec<_> = "abc\n🙂\n".encode_utf16().collect();
    let d = Snapshot::<textify_syntax::Document<Markdown>>::open(Markdown, &text);
    let p = d.syntax().line(0).unwrap().1.source.as_ptr();
    assert!(d.buffer().is_shared());
    d.buffer()
        .chunks(0..3, |chunk| match chunk {
            textify_editor::Chunk::Utf16(v) => assert_eq!(v.as_ptr(), p),
            _ => unreachable!(),
        })
        .unwrap();
    let b = d.buffer().clone();
    drop(d);
    let x = b.edit(0..2, &[88]).unwrap();
    assert_eq!(b.slice(0..text.len()).unwrap(), text);
    assert_eq!(x.slice(0..3).unwrap(), [88, 99, 10]);
    let json: Vec<_> = r#"["a long string"]"#.encode_utf16().collect();
    let d = Snapshot::<textify_json::Document>::open(Json, &json);
    let token = d.syntax().red().token_at(3).unwrap();
    let ptr = token.green().text().unwrap().as_ptr();
    d.buffer()
        .chunks(1..4, |c| match c {
            textify_editor::Chunk::Utf16(v) => assert_eq!(v.as_ptr(), ptr),
            _ => unreachable!(),
        })
        .unwrap();
    let d = Snapshot::<textify_json::Document>::open_owned(Json, &json);
    assert!(!d.buffer().is_shared());
    assert_eq!(
        d.apply(d.transaction(Origin::Local, &[Change::new(3..4, &[])]))
            .unwrap()
            .snapshot
            .buffer()
            .len(),
        json.len() - 1
    );
}

#[test]
fn cross_leaf_unicode_and_mixed_edits() {
    let mut seed = 1934245u32;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as usize % n
    };
    let mut text: Vec<_> = "字🌐\r\na".repeat(1024).encode_utf16().collect();
    text.extend([97; 8192]);
    let mut doc = Snapshot::<textify_syntax::Document<Markdown>>::open(Markdown, &text);
    for i in 0..2000 {
        let n = text.len();
        let from = next(n + 1);
        let bound = if i % 100 == 0 { 6500 } else { 9 };
        let end = n.min(from + next(bound));
        let insert: Vec<_> = (0..next(bound))
            .map(|_| [65, 10, 13, 0xd800, 0xdc00, 35000, 0x7ff, 0x800][next(8)])
            .collect();
        text.splice(from..end, insert.iter().copied());
        let edits = [Change::new(from..end, &insert)];
        doc = doc
            .apply(doc.transaction(Origin::Remote, &edits))
            .unwrap()
            .snapshot;
        let b = doc.buffer();
        let plain = Buffer::new(&text);
        assert_eq!(b.byte_len(), plain.byte_len());
        assert_eq!(b.line_count(), plain.line_count());
        let p = next(text.len() + 1);
        let byte = next(b.byte_len() + 1);
        assert_eq!(b.to_utf16(byte), plain.to_utf16(byte));
        assert_eq!(b.line_col(p), plain.line_col(p));
        assert_eq!(b.to_byte(p), plain.to_byte(p));
        if let Some(v) = b.to_byte(p) {
            assert_eq!(b.to_utf16(v), Some(p))
        }
        let stop = (p + 4096).min(text.len());
        assert_eq!(&b.slice(p..stop).unwrap(), &text[p..stop]);
        if i % 100 == 0 {
            assert_eq!(b.slice(0..text.len()).unwrap(), text)
        }
    }
}

#[test]
fn surrogate_seam_and_error_spans() {
    let mut src = vec![65; 6000];
    src[2999] = 0xd83d;
    src[3000] = 0xde42;
    let d = Snapshot::<textify_json::Document>::open(Json, &src);
    assert!(!d.syntax().diagnostics().is_empty());
    let b = d.buffer();
    assert_eq!(b.to_byte(3000), None);
    for i in 3000..3003 {
        assert_eq!(b.to_utf16(i), None)
    }
    assert_eq!(b.to_utf16(3003), Some(3001));
    assert_eq!(b.slice(0..6000).unwrap(), src);
    let x = b.edit(3000..3000, &[10]).unwrap();
    assert_eq!(x.byte_len(), 6005);
    assert_eq!(x.line_start(1), Some(3001))
}

#[test]
fn errors_that_stay_match_in_both_kinds_of_storage() {
    let items: Vec<_> = (0..200).map(|i| format!(r#"{{"v":{i}}}"#)).collect();
    let valid = format!("[{}]", items.join(","));
    let broken = valid
        .replace(r#""v":20}"#, r#""v":}"#)
        .replace(r#""v":150}"#, r#""v":tru}"#);
    let mut text: Vec<_> = broken.encode_utf16().collect();
    let mut shared = Snapshot::<textify_json::Document>::open(Json, &text);
    let mut owned = Snapshot::<textify_json::Document>::open_owned(Json, &text);
    for i in 0..20 {
        // Two changes at once, on either side of the errors.
        let end = text.len();
        let value = [49 + i % 9];
        let edits = [
            Change::new(6..7, &value),
            Change::new(end - 3..end - 2, &value),
        ];
        for c in edits.iter().rev() {
            text.splice(c.range.clone(), c.insert.iter().copied());
        }
        let fresh = textify_json::Document::new(Json, &text);
        assert_eq!(fresh.diagnostics().len(), 2);
        for d in [&mut shared, &mut owned] {
            *d = d
                .apply(d.transaction(Origin::Local, &edits))
                .unwrap()
                .snapshot;
            assert_eq!(d.buffer().slice(0..text.len()).unwrap(), text);
            assert_eq!(d.syntax().green().source(), text);
            assert_eq!(d.syntax().diagnostics(), fresh.diagnostics());
            assert!(d.syntax().work().submitted < 32);
        }
    }
}
