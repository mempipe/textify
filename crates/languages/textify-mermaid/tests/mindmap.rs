//! The tokens and kind of a line in a mindmap's body.
use MermaidSyntax::{Error, Item, Trivia};
use textify_mermaid::{Mermaid, MermaidSyntax};
use textify_syntax::Document;

#[test]
fn a_line_reads_as_its_parts() {
    for (line, tokens, kind, level) in [
        ("  A\n", r"Indent(  ) Label(A) Eol(\n)", Item, 2),
        ("A\n", r"Label(A) Eol(\n)", Item, 0),
        ("  A", r"Indent(  ) Label(A)", Item, 2),
        ("\tA\n", r"Indent(\t) Label(A) Eol(\n)", Item, 1),
        (
            "                 A\n",
            r"Indent(                 ) Label(A) Eol(\n)",
            Item,
            17,
        ),
        (
            "  a[🧪]\n",
            r"Indent(  ) Id(a) Open([) Label(🧪) Close(]) Eol(\n)",
            Item,
            2,
        ),
        (
            "  id((x))\r\n",
            r"Indent(  ) Id(id) Open((() Label(x) Close())) Eol(\r\n)",
            Item,
            2,
        ),
        ("  []\n", r"Indent(  ) Open([) Close(]) Eol(\n)", Item, 2),
        ("  a(\n", r"Indent(  ) Unknown(a() Eol(\n)", Error, 2),
        (
            "  %% note\n",
            r"Indent(  ) Comment(%% note) Eol(\n)",
            Trivia,
            2,
        ),
        ("  \n", r"Indent(  ) Eol(\n)", Trivia, 2),
        ("~~~\n", r"Fence(~~~) Eol(\n)", Trivia, 0),
    ] {
        let src: Vec<u16> = format!("mindmap\n{line}").encode_utf16().collect();
        let d = Document::new(Mermaid, &src);
        let row = d.line(1).unwrap().1;
        let mut at = 0;
        let mut read = vec![];
        for t in row.tokens.iter() {
            let text = String::from_utf16_lossy(&row.source[at..at + t.width]);
            at += t.width;
            read.push(format!("{:?}({})", t.kind, text.escape_debug()));
        }
        assert_eq!(read.join(" "), tokens, "{line:?}");
        assert_eq!(
            (row.syntax.kind, row.syntax.level),
            (kind, level),
            "{line:?}"
        );
    }
}
