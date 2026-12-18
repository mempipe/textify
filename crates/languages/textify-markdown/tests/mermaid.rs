//! A diagram in a fence reads the same as the diagram alone.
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
        "mindmap\n  root((Plan))\n    a[A]\n",
        "%% note\n\nmindmap\n  root\n",
        "\u{a0}\n%%{init: {\n  \"theme\": \"dark\"\n}}%%\nmindmap\n  root\n",
        "gantt\n  section S\n  T :a1, 2026-12-01, 3d\n",
        "flowchart LR\n  A[x] --> B\n",
        "hello\nmindmap\n  root\n",
        "---\ntitle: Plan\n---\ngantt\n  section S\n",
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
    }
}
