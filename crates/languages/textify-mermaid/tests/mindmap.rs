//! The tokens and line kind of one mindmap topic.
use textify_mermaid::{Mermaid, MermaidSyntax, MermaidToken::*};
use textify_syntax::Document;

#[test]
fn a_topic_line_reads_as_its_parts() {
    use MermaidSyntax::*;
    for (line, tokens, kind, level) in [
        ("  A\n", &[(Indent, 2), (Label, 1), (Eol, 1)][..], Item, 2),
        ("A\n", &[(Label, 1), (Eol, 1)], Item, 0),
        ("  A", &[(Indent, 2), (Label, 1)], Item, 2),
        ("\tA\n", &[(Indent, 1), (Label, 1), (Eol, 1)], Item, 1),
        (
            "                 A\n",
            &[(Indent, 17), (Label, 1), (Eol, 1)],
            Item,
            17,
        ),
        (
            "  a[🧪]\n",
            &[
                (Indent, 2),
                (Id, 1),
                (Open, 1),
                (Label, 2),
                (Close, 1),
                (Eol, 1),
            ],
            Item,
            2,
        ),
        (
            "  id((x))\r\n",
            &[
                (Indent, 2),
                (Id, 2),
                (Open, 2),
                (Label, 1),
                (Close, 2),
                (Eol, 2),
            ],
            Item,
            2,
        ),
        (
            "  []\n",
            &[(Indent, 2), (Open, 1), (Close, 1), (Eol, 1)],
            Item,
            2,
        ),
        ("  a(\n", &[(Indent, 2), (Unknown, 2), (Eol, 1)], Error, 2),
        (
            "  %% note\n",
            &[(Indent, 2), (Comment, 7), (Eol, 1)],
            Trivia,
            2,
        ),
        ("  \n", &[(Indent, 2), (Eol, 1)], Trivia, 2),
        ("~~~\n", &[(Fence, 3), (Eol, 1)], Trivia, 0),
    ] {
        let src: Vec<u16> = format!("mindmap\n{line}").encode_utf16().collect();
        let d = Document::new(Mermaid, &src);
        let row = d.line(1).unwrap().1;
        let read: Vec<_> = row.tokens.iter().map(|t| (t.kind, t.width)).collect();
        assert_eq!(read, tokens, "{line:?}");
        assert_eq!(
            (row.syntax.kind, row.syntax.level),
            (kind, level),
            "{line:?}"
        );
    }
}
