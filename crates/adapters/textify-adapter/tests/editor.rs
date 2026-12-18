use std::sync::Arc;
use textify_adapter::*;
use textify_markdown::MarkdownSyntax as Md;
use textify_mermaid::MermaidSyntax;
use textify_syntax::Language;
fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
#[test]
fn sharing_and_local_positions() {
    let source = units("mindmap\r\n  R\r\n    s[Search]\r\n    Storage");
    let doc = Document::new(Outline, &source);
    let offset = doc.line(2).unwrap().0 + 6;
    let after = doc.edit(offset..offset, &units("Hybrid ")).unwrap();
    assert_eq!(after.rebuilt, 1);
    for i in [0, 1, 3] {
        assert!(Arc::ptr_eq(
            doc.line(i).unwrap().1,
            after.line(i).unwrap().1
        ))
    }
    assert_eq!(after.line(3).unwrap().0, doc.line(3).unwrap().0 + 7);
    assert!(after.edit(0..after.width() + 1, &[]).is_none());
}
#[test]
fn embedded() {
    let text = units("# Test\n```mermaid\nmindmap\n  Root\n    Item\n```\nAfter");
    let d = Document::new(Markdown, &text);
    let pos = d.line(1).unwrap().0 + 3;
    let changed = d.edit(pos..pos + 7, &units("text")).unwrap();
    assert_eq!(
        d.line(4).unwrap().1.syntax.kind,
        Md::Guest(MermaidSyntax::Item)
    );
    assert_eq!(changed.line(4).unwrap().1.syntax.kind, Md::Code);
    assert_eq!(changed.rebuilt, 5);
    assert!(Arc::ptr_eq(
        d.line(6).unwrap().1,
        changed.line(6).unwrap().1
    ));
}
fn differential<L: Language>(grammar: L, src: &str) {
    let mut seed = 5454u32;
    let mut random = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed as usize) % n
    };
    let inputs = [
        "",
        "\n",
        "\r\n",
        "abc",
        "[",
        "## h",
        "\n```mermaid\nmindmap\n  R\n",
        "  ",
        "😀",
        "\n```\n",
        "\r",
        "🔥",
        "%% note\n",
        "  n[Label]\n",
        "\nfoo\n",
    ];
    for _ in 0..50 {
        let mut text = units(src);
        let mut tree = Document::new(grammar, &text);
        for _ in 0..100 {
            let at = random(text.len() + 1);
            let end = at + random((text.len() - at + 1).min(10));
            let payload = units(inputs[random(inputs.len())]);
            tree = tree.edit(at..end, &payload).unwrap();
            text.splice(at..end, payload);
            let full = Document::new(grammar, &text);
            assert_eq!(tree.line_count(), full.line_count());
            assert_eq!(tree.width(), text.len());
            let mut pos = 0;
            for i in 0..full.line_count() {
                let (a, x) = tree.line(i).unwrap();
                let (b, y) = full.line(i).unwrap();
                assert_eq!((a, b), (pos, pos));
                assert_eq!(tree.line_index(a), Some(i));
                assert_eq!(x.source, y.source);
                assert_eq!(x.syntax, y.syntax);
                assert_eq!(x.tokens, y.tokens);
                assert!(x.before() == y.before() && x.after() == y.after());
                pos += x.source.len();
                assert_eq!(&text[a..pos], &*x.source);
            }
            assert_eq!(pos, text.len());
        }
    }
}
#[test]
fn outline_edits() {
    differential(
        Outline,
        "mindmap\n  root((Mempipe))\n    label[🔥]\n    second\n",
    )
}
#[test]
fn markdown_edits() {
    differential(
        Markdown,
        "# Notes\n```mermaid\nmindmap\n  R\n```\n## Next\n",
    )
}

#[test]
fn reparent_and_restore() {
    let s = units("mindmap\n  R\n    A\n      a\n    B\n      b\n    C\n      c\n");
    let d = Document::new(Outline, &s);
    let p = d.line(4).unwrap().0;
    let r = d.red().child(1).unwrap();
    let old = r.child(2).unwrap().child(1).unwrap();
    let nested = d.edit(p..p, &[32, 32]).unwrap();
    let new = nested
        .red()
        .child(1)
        .unwrap()
        .child(1)
        .unwrap()
        .child(3)
        .unwrap();
    assert!(new.green().shares(old.green()));
    assert_eq!(new.range().start, old.range().start + 2);
    assert_eq!(nested.rebuilt, 1);
    let added = d.edit(p..p, &units("    added\n")).unwrap();
    assert_eq!(added.lexed, 1);
    let restored = added.edit(p..p + 10, &[]).unwrap();
    assert_eq!(restored.lexed, 0);
    assert_eq!(restored.dump(), d.dump());
    let same = d.edit(0..s.len(), &s).unwrap();
    assert_eq!(same.rebuilt, 0);
    assert!(same.green().shares(d.green()));
    assert_eq!(same.line_at(s.len()).unwrap().0, d.line_count() - 1);
    assert_eq!(
        same.red()
            .leaves()
            .flat_map(|t| t.green().text().unwrap().to_vec())
            .collect::<Vec<_>>(),
        s
    );
}

#[test]
fn frontmatter_in_the_dump() {
    let s = units("---\ntitle: Plan\n---\nmindmap\n  R\n~~~\n");
    let d = Document::new(Outline, &s);
    let dump = d.dump();
    // Lines follow the width and the line count: a start and four states each.
    let states: Vec<_> = dump[2..32]
        .chunks(5)
        .map(|line| (line[1], line[2]))
        .collect();
    assert_eq!(states, [(0, 2), (2, 2), (2, 0), (0, 0), (0, 0), (0, 1)]);
    // Then the tree: a kind, a range and a child count each, and a token's text.
    let (mut at, mut kinds) = (32, vec![]);
    while at < dump.len() {
        let kind = dump[at];
        kinds.push(kind);
        at += 4;
        if matches!(kind, 6..=16 | 19) {
            at += (dump[at - 2] - dump[at - 3]) as usize
        }
    }
    let frontmatter = [17, 16, 15, 18, 19, 19, 19, 19, 19, 17, 16, 15];
    let diagram = [5, 6, 15, 1, 2, 10, 6, 15, 4, 14, 15];
    assert_eq!(kinds, [&[0][..], &frontmatter, &diagram].concat());
    let p = d.line(1).unwrap().0 + 7;
    let edited = d.edit(p..p + 4, &units("Roadmap")).unwrap();
    let restored = edited.edit(p..p + 7, &units("Plan")).unwrap();
    assert_eq!((edited.rebuilt, restored.rebuilt), (1, 1));
    assert_ne!(edited.dump(), dump);
    assert_eq!(restored.dump(), dump);
}

#[test]
fn layouts_and_checkpoints() {
    let d = Document::new(Outline, &units("mindmap\n  a[One]\n  b[Two]\n"));
    let labels = &d.line(1).unwrap().1.tokens;
    assert_eq!(labels.bytes(), 16);
    assert!(Arc::ptr_eq(labels, &d.line(2).unwrap().1.tokens));
    let t = d.red().token_at(12).unwrap();
    assert_eq!(t.range(), 12..15);
    assert_eq!(
        t.parent().unwrap().green().kind(),
        textify_syntax::Kind::Node(MermaidSyntax::Item)
    );
    let next = d.replace(&t, &[88]).unwrap();
    assert!(next.replace(&t, &[]).is_none());
    assert_eq!(t.green().text().unwrap(), &[79, 110, 101]);
    assert_eq!(
        next.red().token_at(12).unwrap().green().text(),
        Some(&[88][..])
    );
    // A broken header names a diagram Textify doesn't read, so each line
    // below it is lexed again as text.
    let broken = d.edit(0..1, &[88]).unwrap();
    assert_eq!((broken.lexed, broken.rebuilt), (3, 3));
}

#[test]
fn red_cursor_and_direct_lookups_agree() {
    let d = Document::new(
        Outline,
        &units("mindmap\r\n  root((Heap))\n    a[Search]\n  %% note\n  😄"),
    );
    let items = d.red().leaves().collect::<Vec<_>>();
    let mut start = 0;
    for leaf in &items {
        assert_eq!(leaf.range().start, start);
        let direct = d.red().token_at(start).unwrap();
        assert!(leaf.green().shares(direct.green()));
        assert_eq!(leaf.range(), direct.range());
        assert_eq!(leaf.index(), direct.index());
        assert_eq!(leaf.leaves().count(), 1);
        let mut a = leaf.parent();
        let mut b = direct.parent();
        while let (Some(x), Some(y)) = (a, b) {
            assert_eq!(x.range(), y.range());
            assert_eq!(x.index(), y.index());
            assert!(x.green().shares(y.green()));
            a = x.parent();
            b = y.parent();
        }
        assert!(a.is_none() && b.is_none());
        start = leaf.range().end;
    }
    assert_eq!(start, d.width());
}
