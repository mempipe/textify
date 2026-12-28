//! The header says which diagram the lines below it are.
use MermaidSyntax::{Block, Header, Item, Message, Nodes, Trivia};
use textify_mermaid::{Mermaid, MermaidSyntax};
use textify_syntax::Document;

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn kinds(s: &str) -> Vec<MermaidSyntax> {
    let d = Document::new(Mermaid, &u(s));
    (0..d.line_count())
        .map(|i| d.line(i).unwrap().1.syntax.kind)
        .collect()
}
/// The tokens of each line, without its line ending.
fn tokens(s: &str) -> Vec<String> {
    let d = Document::new(Mermaid, &u(s));
    (0..d.line_count())
        .map(|i| {
            let line = d.line(i).unwrap().1;
            let mut at = 0;
            let mut out = vec![];
            for t in line.tokens.iter() {
                let piece = String::from_utf16_lossy(&line.source[at..at + t.width]);
                at += t.width;
                if piece.trim_end_matches(['\r', '\n']) == piece {
                    out.push(format!("{:?}({piece})", t.kind))
                }
            }
            out.join(" ")
        })
        .collect()
}

#[test]
fn blank_and_comment_lines_can_come_before_the_header() {
    assert_eq!(
        kinds("\n%% note\n%%{init: {\"theme\": \"dark\"}}%%\nmindmap\n  root\n"),
        [Trivia, Trivia, Trivia, Header, Item]
    );
    assert_eq!(kinds("  mindmap\n  root\n"), [Header, Item]);
}

/// Mermaid 11.17.2 accepts the first two, and rejects the others because
/// they name no diagram it knows, or one in another case. Textify
/// reads none of them, so it keeps each as text and reports nothing.
#[test]
fn a_diagram_textify_does_not_read_is_text() {
    for source in [
        "classDiagram\n  A <|-- B\n",
        "%% note\n\nstateDiagram-v2\n  A --> B\n",
        "flowchart-v2 LR\n  A --> B\n",
        "Flowchart LR\n  A --> B\n",
        "graphs LR\n  A --> B\n",
        "sequenceDiagrams\n  A->>B: hi\n",
        "SequenceDiagram\n  A->>B: hi\n",
        "Gantt\n  section S\n",
        "mindma\n  root\n    a[A\n",
        "Mindmap\n  root\n",
        "mindmap  \n  root\n",
        "hello\nmindmap\n  root\n",
    ] {
        let kinds = kinds(source);
        let header = kinds.iter().position(|&k| k == Header).unwrap();
        assert!(kinds[..header].iter().all(|&k| k == Trivia), "{source:?}");
        assert!(
            kinds[header + 1..].iter().all(|&k| k == Trivia),
            "{source:?}"
        );
        for line in &tokens(source)[header + 1..] {
            assert!(
                line.is_empty() || line.starts_with("Literal("),
                "{source:?}: {line}"
            );
        }
    }
}

/// As in Mermaid, statements and comments can follow this header on its line.
#[test]
fn a_sequence_header_ends_after_its_word() {
    for (rest, read) in [
        (" ", "Space( )"),
        (" %% c", "Space( ) Comment(%% c)"),
        ("# c", "Comment(# c)"),
        (";", "Separator(;)"),
        (" loop", "Space( ) Block(loop)"),
    ] {
        let source = format!("sequenceDiagram{rest}\nA->>B: hi\n");
        assert_eq!(kinds(&source), [Header, Message], "{rest}");
        let header = &tokens(&source)[0];
        assert_eq!(header, &format!("Header(sequenceDiagram) {read}"));
    }
    assert_eq!(kinds("  sequenceDiagram\nA->>B: hi\n"), [Header, Message]);
    assert_eq!(
        kinds("sequenceDiagram %%{init: {\n}}%%\nA->>B: hi\n"),
        [Header, Trivia, Message]
    );
}

/// Mermaid takes a direction, and then a `;` or the end of the line.
#[test]
fn a_flowchart_header_has_a_direction() {
    for (header, read) in [
        ("flowchart", "Header(flowchart)"),
        ("  graph TD", "Space(  ) Header(graph) Space( ) Value(TD)"),
        (
            "flowchart-elk LR ",
            "Header(flowchart-elk) Space( ) Value(LR) Space( )",
        ),
        ("graph >", "Header(graph) Space( ) Value(>)"),
        (
            "flowchart v;",
            "Header(flowchart) Space( ) Value(v) Separator(;)",
        ),
        ("flowchart lr", "Header(flowchart) Space( ) Unexpected(lr)"),
        (
            "graph LR A",
            "Header(graph) Space( ) Value(LR) Space( ) Unexpected(A)",
        ),
        (
            "graph %%{a: {}}%%",
            "Header(graph) Space( ) Comment(%%{a: {}}%%)",
        ),
    ] {
        let source = format!("{header}\nA --> B\n");
        assert_eq!(kinds(&source), [Header, Nodes], "{header}");
        assert_eq!(tokens(&source)[0], read);
    }
    // Statements can follow on the same line.
    let source = "graph TD;A-->B;subgraph x\nC\nend\n";
    assert_eq!(kinds(source), [Header, Nodes, Block]);
}

#[test]
fn frontmatter_comes_before_any_header() {
    let source = "---\ntitle: Plan\n---\nclassDiagram\n  A --> B\n";
    let kinds = kinds(source);
    assert_eq!(kinds[2..], [MermaidSyntax::Delimiter, Header, Trivia]);
    assert_eq!(tokens(source)[4], "Literal(  A --> B)");
}

/// A line of the diagram is one token, whatever it holds.
#[test]
fn a_line_of_text_is_one_token() {
    assert_eq!(
        tokens("classDiagram x\n  A[x] :a1, 3d\n\n%% c\n"),
        [
            "Header(classDiagram x)",
            "Literal(  A[x] :a1, 3d)",
            "",
            "Literal(%% c)"
        ]
    );
}

/// Mermaid 11.17.2 rejects an unclosed object but accepts a word argument
/// without a closer. Textify requires the closer before the header in both cases.
#[test]
fn a_directive_can_span_lines_before_the_header() {
    assert_eq!(
        kinds("%%{init: {\n  \"theme\": \"dark\"\n}}%%\nmindmap\n  root\n"),
        [Trivia, Trivia, Trivia, Header, Item]
    );
    assert_eq!(
        kinds("---\ntitle: Plan\n---\n%%{init: {\n}}%%\nmindmap\n  root\n")[3..],
        [Trivia, Trivia, Header, Item]
    );
    let open = kinds("%%{init: {\n  \"theme\": \"dark\"\nmindmap\n  root\n");
    assert!(open.iter().all(|&k| k == Trivia), "{open:?}");
    assert_eq!(kinds("%%{init: dark\nmindmap\nroot"), [Trivia; 3]);
    assert_eq!(
        kinds("%%{init: {}}%% %%{}\nmindmap\nroot"),
        [Trivia, Header, Item]
    );
}

/// Mermaid skips any whitespace JavaScript knows before the header.
#[test]
fn unicode_whitespace_comes_before_the_header() {
    for space in ["\u{a0}", "\u{feff}", "\u{3000}"] {
        assert_eq!(
            kinds(&format!("{space}\nmindmap\n  root\n")),
            [Trivia, Header, Item],
            "{space:?}"
        );
        assert_eq!(
            kinds(&format!("{space}mindmap\n  root\n")),
            [Header, Item],
            "{space:?}"
        );
    }
}
