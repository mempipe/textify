//! A diagram in a fence reads the same as the diagram alone, errors included.
#![cfg(feature = "mermaid")]
use textify_markdown::{Markdown, MarkdownSyntax, MarkdownToken};
use textify_mermaid::Mermaid;
use textify_syntax::Document;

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
        "gantt\n%%{wrap:\ntrue % note\nTask :2026-01-01, 1d\n",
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
    }
}
