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
    for (open, close) in [
        ("```mermaid\n", "```\n"),
        ("~~~~ mermaid a b \r\n", "~~~~~ \n"),
    ] {
        reads_as_it_does_alone(open, close)
    }
}
fn reads_as_it_does_alone(open: &str, close: &str) {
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
        "classDiagram\n  A[x] --> B\n",
        "flowchart LR\n  A[\"x\ny\"] -->\n  subgraph a\n    subgraph b\n      B-- t\n    end\n",
        "hello\nmindmap\n  root\n",
        "---\ntitle: Plan\n---\ngantt\n  section S\n",
        "gantt\n  T :a1, 2026-12-01,\n  :1d\n  weekday\n  A :a, b, c, d\n",
        "sequenceDiagram\n  A->>B: x\n  alt a\n    A->>\n  else b\n    loop c\n    end\n",
    ] {
        let alone = Document::new(Mermaid, &u(diagram));
        let fenced = Document::new(Markdown, &u(&format!("{open}{diagram}{close}")));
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
        let fence = open.len();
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
        let start = format!("# Plan\n{open}");
        let mut nested = vec![];
        alone.visit_tree(0..alone.width(), &mut |kind, range, depth| {
            let kind = match kind {
                Kind::Document => return,
                Kind::Branch => Kind::Branch,
                Kind::Node(k) => Kind::Node(MarkdownSyntax::Guest(k)),
                Kind::Token(k) => Kind::Token(MarkdownToken::Guest(k)),
            };
            let range = range.start + start.len()..range.end + start.len();
            nested.push((kind, range, depth + 2));
        });
        for end in [String::new(), format!("{close}After\n")] {
            let d = Document::new(Markdown, &u(&format!("{start}{diagram}{end}")));
            let mut all = vec![];
            d.visit_tree(0..d.width(), &mut |kind, range, depth| {
                all.push((kind, range, depth))
            });
            let fence = |e: &&(_, _, _)| e.0 == Kind::Node(MarkdownSyntax::Fence);
            let opening = all.iter().position(|e| fence(&e)).unwrap() + 1;
            let found: Vec<_> = all[opening..]
                .iter()
                .skip_while(
                    |e| matches!(e.0, Kind::Token(k) if !matches!(k, MarkdownToken::Guest(_))),
                )
                .take_while(|e| !fence(e))
                .collect();
            assert_eq!(found, nested.iter().collect::<Vec<_>>(), "{diagram:?}");
            let depth = |kind| all.iter().rfind(|e| e.0 == Kind::Node(kind)).unwrap().2;
            assert_eq!(depth(MarkdownSyntax::Fence), 3);
            if !end.is_empty() {
                assert_eq!(depth(MarkdownSyntax::Paragraph), 2);
            }
        }
    }
}
/// The tokens of the opening line, and whether the fence holds a diagram.
fn opening(line: &str) -> (Vec<(MarkdownToken, usize)>, bool) {
    let d = Document::new(Markdown, &u(&format!("{line}\nmindmap\n  a\n")));
    let tokens = d.line(0).unwrap().1.tokens.iter();
    let kind = d.line(2).unwrap().1.syntax.kind;
    let diagram = matches!(kind, MarkdownSyntax::Guest(_));
    assert!(diagram || kind == MarkdownSyntax::Code, "{line:?}");
    (tokens.map(|t| (t.kind, t.width)).collect(), diagram)
}
#[test]
fn a_fence_is_a_diagram_when_its_first_word_says_so() {
    use MarkdownToken::*;
    for (line, tokens, diagram) in [
        ("```mermaid", vec![(CodeFence, 3), (Info, 7)], true),
        ("```mermaid ", vec![(CodeFence, 3), (Info, 8)], true),
        (
            "```mermaid\ttitle=Plan",
            vec![(CodeFence, 3), (Info, 18)],
            true,
        ),
        (
            "``` \tmermaid x",
            vec![(CodeFence, 3), (Indent, 2), (Info, 9)],
            true,
        ),
        ("`````mermaid", vec![(CodeFence, 5), (Info, 7)], true),
        (
            "  ~~~mermaid `",
            vec![(Indent, 2), (CodeFence, 3), (Info, 9)],
            true,
        ),
        ("```Mermaid", vec![(CodeFence, 3), (Info, 7)], false),
        ("```mermaidx", vec![(CodeFence, 3), (Info, 8)], false),
        ("```{mermaid}", vec![(CodeFence, 3), (Info, 9)], false),
        ("```mermaid{a: b}", vec![(CodeFence, 3), (Info, 13)], false),
        ("```x mermaid", vec![(CodeFence, 3), (Info, 9)], false),
        ("```", vec![(CodeFence, 3)], false),
    ] {
        let (mut found, holds) = opening(line);
        assert_eq!(found.pop(), Some((Eol, 1)));
        assert_eq!((found, holds), (tokens, diagram), "{line:?}");
    }
}
/// Only the same mark, at least as many times, closes a diagram. The same goes for
/// one in a quote, an item or a footnote.
#[test]
fn a_diagram_ends_as_code_does() {
    for (open, inside, close) in [
        ("```mermaid", ["~~~", "``"], "````"),
        ("````mermaid x", ["```", "~~~~"], "````  "),
        ("~~~ mermaid", ["```", "~~"], "  ~~~"),
    ] {
        for (first, rest) in [("", ""), ("> ", "> "), ("- ", "  "), ("[^1]: ", "    ")] {
            let mut text = format!("{first}{open}\n{rest}mindmap\n");
            for line in inside.iter().chain(&[close, "b"]) {
                text += &format!("{rest}{line}\n")
            }
            let d = Document::new(Markdown, &u(&text));
            let kind = |i| d.line(i).unwrap().1.syntax.kind;
            for i in 1..4 {
                assert!(matches!(kind(i), MarkdownSyntax::Guest(_)), "{text:?}");
            }
            assert_eq!(kind(4), MarkdownSyntax::Fence, "{text:?}");
            assert_eq!(kind(5), MarkdownSyntax::Paragraph, "{text:?}");
        }
    }
}
/// Each line of a note keeps two of these, also without a diagram.
#[test]
fn a_mode_is_at_most_eight_bytes() {
    assert!(size_of::<textify_markdown::Mode>() <= 8)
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
