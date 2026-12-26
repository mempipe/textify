//! A diagram in a fence reads the same as the diagram alone, errors included.
#![cfg(feature = "mermaid")]
use textify_markdown::{Markdown, MarkdownSyntax, MarkdownToken};
use textify_mermaid::Mermaid;
use textify_syntax::{Document, Kind};

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn a_fenced_diagram_reads_as_it_does_alone() {
    for diagram in [
        "---\u{a0}\ntitle: plan\n---\u{a0}\nmindmap\nroot\n  a\n\u{a0}%% [foo\n    b\n",
        "---\ntitle: plan\n",
        "mindmap\nroot\n  f[]\r\n  a[\"two\nlines\"]\n  ::icon(fa\n)\n  :::red\n  x[\"🧪\n",
        "mindmap\nroot\n  ::icon(fa\n",
        "mindmap\n  root((Plan))\n    a[A]\n",
        "mindmap\n  root\n\ta(\n    a[🧪\n    b[B]\r\n  %% note\n~~~\n  [kept\n~~~\n",
        "%% note\n\nmindmap\n  root\n",
        "\u{a0}\n%%{init: {\n  \"theme\": \"dark\"\n}}%%\nmindmap\n  root\n",
        "gantt\n  section S\n  T :a1, 2026-12-01, 3d\n",
        "flowchart LR\n  A[x] --> B\n",
        "hello\nmindmap\n  root\n",
        "---\ntitle: Plan\n---\ngantt\n  section S\n",
        "gantt\n  T :a1, 2026-12-01,\n  :1d\n  weekday\n  A :a, b, c, d\n",
    ] {
        let alone = Document::new(Mermaid, &u(diagram));
        let fenced = Document::new(Markdown, &u(&format!("```mermaid\n{diagram}```\n")));
        assert_eq!(fenced.line_count(), alone.line_count() + 2, "{diagram:?}");
        for i in 0..alone.line_count() {
            let (a, f) = (alone.line(i).unwrap().1, fenced.line(i + 1).unwrap().1);
            assert_eq!(
                f.syntax.kind,
                MarkdownSyntax::Guest(a.syntax.kind),
                "{diagram:?}"
            );
            assert_eq!(f.syntax.level, a.syntax.level, "{diagram:?}");
            let tokens: Vec<_> = a
                .tokens
                .iter()
                .map(|t| (MarkdownToken::Guest(t.kind), t.width))
                .collect();
            let wrapped: Vec<_> = f.tokens.iter().map(|t| (t.kind, t.width)).collect();
            assert_eq!(wrapped, tokens, "{diagram:?}");
        }
        let fence = "```mermaid\n".len();
        let errors: Vec<_> = alone
            .diagnostics()
            .into_iter()
            .map(|d| {
                (
                    MarkdownToken::Guest(d.kind),
                    d.range.start + fence..d.range.end + fence,
                )
            })
            .collect();
        let reported: Vec<_> = fenced
            .diagnostics()
            .into_iter()
            .map(|d| (d.kind, d.range))
            .collect();
        assert_eq!(reported, errors, "{diagram:?}");

        // The tree is the same too, two groups deeper: a heading and the fence.
        let open = "# Plan\n```mermaid\n";
        let mut nested = vec![];
        alone.visit_tree(0..alone.width(), &mut |kind, range, depth| {
            let kind = match kind {
                Kind::Document => return,
                Kind::Branch => Kind::Branch,
                Kind::Node(k) => Kind::Node(MarkdownSyntax::Guest(k)),
                Kind::Token(k) => Kind::Token(MarkdownToken::Guest(k)),
            };
            let range = range.start + open.len()..range.end + open.len();
            nested.push((kind, range, depth + 2));
        });
        for close in ["", "```\nAfter\n"] {
            let d = Document::new(Markdown, &u(&format!("{open}{diagram}{close}")));
            let mut all = vec![];
            d.visit_tree(0..d.width(), &mut |kind, range, depth| {
                all.push((kind, range, depth))
            });
            let fence = |e: &&(_, _, _)| e.0 == Kind::Node(MarkdownSyntax::Fence);
            // The opening line has two tokens.
            let start = all.iter().position(|e| fence(&e)).unwrap() + 3;
            let found: Vec<_> = all[start..].iter().take_while(|e| !fence(e)).collect();
            assert_eq!(found, nested.iter().collect::<Vec<_>>(), "{diagram:?}");
            let depth = |kind| all.iter().rfind(|e| e.0 == Kind::Node(kind)).unwrap().2;
            assert_eq!(depth(MarkdownSyntax::Fence), 3);
            if !close.is_empty() {
                assert_eq!(depth(MarkdownSyntax::Paragraph), 2);
            }
        }
    }
}
/// Without its name, a diagram is code. What follows the fence is the same.
#[test]
fn another_fence_leaves_the_rest_alone() {
    let d = Document::new(Markdown, &u("# a\n```mermaid\nmindmap\n  b\n```\nc\n"));
    let next = d.edit(7..14, &u("text")).unwrap();
    let kind = |d: &Document<_>| d.line(3).unwrap().1.syntax.kind;
    assert!(matches!(kind(&d), MarkdownSyntax::Guest(_)));
    assert_eq!(kind(&next), MarkdownSyntax::Code);
    assert_eq!(next.rebuilt, 4);
    assert!(std::sync::Arc::ptr_eq(
        d.line(5).unwrap().1,
        next.line(5).unwrap().1
    ));
}
