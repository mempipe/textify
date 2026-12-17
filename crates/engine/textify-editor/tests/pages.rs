#![cfg(feature = "syntax")]
use textify_editor::{Buffer, Change, Chunk, Origin, Snapshot};
use textify_json::{Document, Json};

fn assert_reads(b: &Buffer, x: &[u16]) {
    assert_eq!(b.len(), x.len());
    let mut scratch = vec![55; 99];
    for n in [0, 1, 127, 4096, 8192, 8193, 65536] {
        let mut offsets = vec![
            0,
            1,
            4095,
            8189,
            8192,
            8193,
            16383,
            65534,
            x.len() / 2,
            x.len().saturating_sub(n),
            x.len(),
        ];
        offsets.extend((0..x.len()).step_by(3581));
        for from in offsets {
            if from > x.len() {
                continue;
            }
            let to = (from + n).min(x.len());
            b.read_into(from..to, &mut scratch).unwrap();
            assert_eq!(&scratch, x.get(from..to).unwrap());
            assert_eq!(b.unit(from), x.get(from).copied());
        }
    }
    let before = scratch.clone();
    assert_eq!(b.read_into(0..x.len() + 1, &mut scratch), None);
    assert_eq!(scratch, before);
    let mut streamed = vec![];
    b.chunks(0..x.len(), |c| c.append_to(&mut streamed))
        .unwrap();
    assert_eq!(streamed, x)
}

#[test]
fn pages_are_borrowed_and_edit_safe() {
    let txt = format!(
        "[{}]",
        (0..10000)
            .map(|i| format!(r#""name{i:05}""#))
            .collect::<Vec<_>>()
            .join(",")
    );
    let mut x = txt.encode_utf16().collect::<Vec<_>>();
    let initial = Snapshot::<Document>::open(Json, &x);
    let mut count = 0;
    initial
        .buffer()
        .chunks(0..x.len(), |c| {
            if let Chunk::Utf16(block) = c {
                if count == 0 {
                    let cursor = initial.syntax().red().token_at(3).unwrap();
                    assert_eq!(cursor.green().text().unwrap().as_ptr(), block[1..].as_ptr());
                }
                count += 1
            } else {
                panic!()
            }
        })
        .unwrap();
    assert!(count <= 16);
    let mut doc = initial.clone();
    let old = x.clone();
    for i in 0..1200 {
        let p = 4 + ((i * 181) % 10000) * 12;
        let ch = [(65 + i % 26) as u16];
        x[p] = ch[0];
        doc = doc
            .apply(doc.transaction(Origin::Local, &[Change::new(p..p + 1, &ch)]))
            .unwrap()
            .snapshot;
        if i % 150 == 0 {
            assert!(doc.syntax().diagnostics().is_empty());
            assert_eq!(doc.syntax().green().source(), x);
            assert_reads(doc.buffer(), &x)
        }
    }
    assert_reads(initial.buffer(), &old);
    assert_reads(doc.buffer(), &x);
    // A cross-page deletion spanning hundreds of full tokens.
    let r = 1201..72001;
    x.drain(r.clone());
    let d = doc
        .apply(doc.transaction(Origin::Remote, &[Change::new(r, &[])]))
        .unwrap()
        .snapshot;
    assert_reads(d.buffer(), &x);
    assert_eq!(d.syntax().green().source(), x);
}

#[test]
fn oversized_lines_and_tokens_never_wrap() {
    for n in [8191, 8192, 8193, 65534, 65535, 65536, 90000] {
        let src = format!("[{},0]", format_args!("\"{}\"", "a".repeat(n - 2)));
        let mut x = src.encode_utf16().collect::<Vec<_>>();
        let d = Snapshot::<Document>::open(Json, &x);
        assert_reads(d.buffer(), &x);
        let changed = d.buffer().edit(3..n - 1, &[98]).unwrap();
        x.splice(3..n - 1, [98]);
        assert_reads(&changed, &x);
        let mut lines = vec![97; n - 1];
        lines.extend([10, 98, 10, 99]);
        let s = Snapshot::<textify_syntax::Document<textify_markdown::Markdown>>::open(
            textify_markdown::Markdown,
            &lines,
        );
        assert_reads(s.buffer(), &lines);
        let b = s.buffer().edit(n - 1..n + 1, &[13, 10]).unwrap();
        lines.splice(n - 1..n + 1, [13, 10]);
        assert_reads(&b, &lines)
    }
}
#[test]
fn missing_tokens_and_broken_input() {
    let src = format!("{{\"a\": ,\"b\":\"{}\",\"c\":3}}", "🙂".repeat(14000));
    let mut x: Vec<_> = src.encode_utf16().collect();
    let d = Snapshot::<Document>::open(Json, &x);
    assert!(!d.syntax().diagnostics().is_empty());
    assert_reads(d.buffer(), &x);
    let b = d.buffer().edit(5..5, &[49]).unwrap();
    x.insert(5, 49);
    assert_reads(&b, &x)
}
