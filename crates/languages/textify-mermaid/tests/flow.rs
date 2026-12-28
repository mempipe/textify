//! Flowcharts. Whether Mermaid 13.0.0 accepts each source was checked with its
//! parser, and so were the nodes, links and texts it reads.
use MermaidSyntax::{Block, Directive, Error, Nodes, Trivia};
use MermaidToken as T;
use textify_mermaid::{Mermaid, MermaidSyntax, MermaidToken};
use textify_syntax::{Document, Kind};

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn chart(body: &str) -> Document<Mermaid> {
    Document::new(Mermaid, &u(&format!("flowchart LR\n{body}")))
}
/// The kind of each line after the header.
fn kinds(body: &str) -> Vec<MermaidSyntax> {
    let d = chart(body);
    (1..d.line_count())
        .map(|i| d.line(i).unwrap().1.syntax.kind)
        .collect()
}
/// The tokens of a line, without space and its line ending.
fn tokens_of(body: &str, line: usize) -> String {
    let d = chart(body);
    let row = d.line(line).unwrap().1;
    let mut at = 0;
    let mut out = vec![];
    for t in row.tokens.iter() {
        let piece = String::from_utf16_lossy(&row.source[at..at + t.width]);
        at += t.width;
        if !matches!(t.kind, T::Eol | T::Space) {
            out.push(format!("{:?}({piece})", t.kind))
        }
    }
    out.join(" ")
}
fn tokens(line: &str) -> String {
    tokens_of(line, 1)
}
/// The kinds of the errors in a chart.
fn errors(body: &str) -> Vec<MermaidToken> {
    let d = chart(body);
    d.diagnostics().iter().map(|d| d.kind).collect()
}
/// The lines after the header, each in parentheses, with brackets around a branch.
fn tree(body: &str) -> String {
    let source = u(&format!("flowchart LR\n{body}"));
    let mut out = String::new();
    let mut open = vec![];
    Document::new(Mermaid, &source)
        .visit_tree(0..source.len(), &mut |kind, range, depth| {
            while open.pop_if(|branch| *branch >= depth).is_some() {
                out.push(']')
            }
            match kind {
                Kind::Branch => {
                    out.push('[');
                    open.push(depth)
                }
                Kind::Node(_) if !range.is_empty() && range.start > 0 => {
                    let text = String::from_utf16(&source[range]).unwrap();
                    out += &format!("({})", text.trim())
                }
                _ => {}
            }
        })
        .unwrap();
    out + &"]".repeat(open.len())
}

#[test]
fn a_node_has_its_parts() {
    assert_eq!(
        tokens("  A[Start here]:::hot"),
        "Node(A) Open([) Label(Start here) Close(]) Keyword(:::) Value(hot)"
    );
    assert_eq!(
        tokens("A@{ shape: rect, label: \"a } b\" } --> B:::hot @{ shape: rect }"),
        "Node(A) Literal(@{ shape: rect, label: \"a } b\" }) Arrow(-->) Node(B) \
         Keyword(:::) Value(hot) Literal(@{ shape: rect })"
    );
    // Many units can be in an ID, and so can a word that starts with a keyword.
    for id in [
        "a-b",
        "a.b_c",
        "a:b",
        "A&B",
        "A,B",
        "1a",
        "日本",
        "é",
        "endpoint",
        "End",
        "classy",
        "v",
        "default",
        "click-me",
        "direction",
        "accTitle",
        "a/b",
        "#1",
    ] {
        assert_eq!(tokens(id), format!("Node({id})"));
        assert_eq!(kinds(id), [Nodes], "{id}");
    }
    assert_eq!(tokens("x --> o"), "Node(x) Arrow(-->) Node(o)");
}

#[test]
fn every_shape_is_read() {
    for (open, close) in [
        ("[", "]"),
        ("(", ")"),
        ("([", "])"),
        ("[[", "]]"),
        ("[(", ")]"),
        ("((", "))"),
        ("(((", ")))"),
        (">", "]"),
        ("{", "}"),
        ("{{", "}}"),
        ("[/", "/]"),
        ("[\\", "\\]"),
        ("[/", "\\]"),
        ("[\\", "/]"),
        ("(-", "-)"),
    ] {
        for label in ["x y", "\"x (y)\"", "\"`x`\""] {
            let line = format!("A{open}{label}{close} --> B");
            assert_eq!(
                tokens(&line),
                format!("Node(A) Open({open}) Label({label}) Close({close}) Arrow(-->) Node(B)")
            );
            assert_eq!(errors(&line), [], "{line}");
        }
        for label in ["\"x\ny\"", "\"`x\ny`\""] {
            let body = format!("A{open}{label}{close} --> B\n");
            assert_eq!(errors(&body), [], "{body}");
            assert!(tokens_of(&body, 2).ends_with(&format!("Close({close}) Arrow(-->) Node(B)")));
        }
        assert_eq!(errors(&format!("A{open}x\nB")), [T::MissingClose], "{open}");
        assert_eq!(
            errors(&format!("A{open}{close}")),
            [T::MissingLabel],
            "{open}"
        );
    }
    assert_eq!(
        tokens("A[|a:b|c]"),
        "Node(A) Open([|) Literal(a:b) Mark(|) Label(c) Close(])"
    );
}

#[test]
fn every_arrow_is_read() {
    for arrow in [
        "-->", "---", "--x", "--o", "<-->", "x--x", "o--o", "------>", "-.->", "-.-", "-..->",
        "<-.->", "==>", "===", "<==>", "====>", "~~~", "~~~~",
    ] {
        assert_eq!(
            tokens(&format!("A {arrow} B")),
            format!("Node(A) Arrow({arrow}) Node(B)")
        );
        assert_eq!(errors(&format!("A{arrow} B\n")), [], "{arrow}");
        assert_eq!(errors(&format!("A {arrow}")), [T::MissingId], "{arrow}");
    }
    // As in Mermaid, an `o` or `x` right after the dashes is part of the arrow.
    assert_eq!(tokens("A---oB"), "Node(A) Arrow(---o) Node(B)");
}

#[test]
fn a_link_can_have_text_and_an_id() {
    assert_eq!(
        tokens("A -->|yes, now| B"),
        "Node(A) Arrow(-->) Open(|) Label(yes, now) Close(|) Node(B)"
    );
    for (start, end) in [("--", "-->"), ("==", "==>"), ("-.", ".->"), ("<--", "--x")] {
        assert_eq!(
            tokens(&format!("A {start} yes now {end} B")),
            format!("Node(A) Arrow({start}) Label(yes now) Arrow({end}) Node(B)")
        );
    }
    assert_eq!(
        tokens("A -. \"v1.2\" .-> B"),
        "Node(A) Arrow(-.) Label(\"v1.2\") Arrow(.->) Node(B)"
    );
    assert_eq!(
        tokens("A -- a ~~~ b... --> B"),
        "Node(A) Arrow(--) Label(a ~~~ b...) Arrow(-->) Node(B)"
    );
    assert_eq!(
        tokens("A e1@--> B"),
        "Node(A) Id(e1) Mark(@) Arrow(-->) Node(B)"
    );
    assert_eq!(
        tokens("e1 @{ animate: true }"),
        "Node(e1) Literal(@{ animate: true })"
    );
}

#[test]
fn a_line_can_hold_several_links() {
    assert_eq!(
        tokens("A & B-->C -.- D & E"),
        "Node(A) Mark(&) Node(B) Arrow(-->) Node(C) Arrow(-.-) Node(D) Mark(&) Node(E)"
    );
    assert_eq!(
        tokens("A-->B; C[a;b]-->D;"),
        "Node(A) Arrow(-->) Node(B) Separator(;) \
         Node(C) Open([) Label(a;b) Close(]) Arrow(-->) Node(D) Separator(;)"
    );
}

/// As in Mermaid, a link can start or end a line, also with other lines between.
#[test]
fn a_link_can_go_on_in_the_next_line() {
    for body in [
        "A -->\nB",
        "A\n--> B",
        "A\n\n%% c\n  --> B\n  --> C",
        "A -->\n\n%% c\nB & C",
        "A[\"x\ny\"]\n--> B",
        "subgraph \"a\nb\" [Title]\nend",
        "A -->\n%%{a: {\n}}%%\nB",
    ] {
        assert_eq!(errors(body), [], "{body}");
    }
    for (body, found) in [
        ("--> B", vec![T::MissingId]),
        ("A;\n--> B", vec![T::MissingId]),
        ("subgraph a\nend\n--> B", vec![T::MissingId]),
        ("subgraph a [\"x\ny\"]\n--> B\nend", vec![T::MissingId]),
        ("A -->\n%%{a: {", vec![T::MissingId]),
        ("class A x\n--> B", vec![T::MissingId]),
        ("A --> ;B", vec![T::MissingId]),
        ("A -->\n;B", vec![T::MissingId]),
        ("subgraph a\nA -->\nend", vec![T::MissingId]),
        ("A -->\nclass A x", vec![T::MissingId]),
        ("A -->\ndirection TB", vec![T::MissingId]),
        ("A -->\naccTitle: x", vec![T::MissingId]),
        // Here Mermaid needs the node on the same line.
        ("A -->|x|\nB", vec![T::MissingId]),
        ("A &\nB", vec![T::MissingId]),
        // An ID can't start a line that goes on with a link.
        ("A\ne1@--> B", vec![T::Unexpected]),
    ] {
        assert_eq!(errors(body), found, "{body}");
    }
    assert_eq!(kinds("A -->\nB\n--> C"), [Nodes, Nodes, Nodes]);
    assert_eq!(kinds("subgraph a\nA -->\nend"), [Block, Nodes, Block]);
}

/// A quoted label can go on in the next lines. Mermaid lets any label do that.
#[test]
fn a_quoted_label_can_span_lines() {
    let body = "A[\"one\n %% c\n two\"] --> B\nC";
    assert_eq!(errors(body), []);
    assert_eq!(kinds(body), [Nodes, Trivia, Trivia, Nodes]);
    assert_eq!(tokens_of(body, 1), "Node(A) Open([) Label(\"one)");
    assert_eq!(tokens_of(body, 2), "Comment(%% c)");
    assert_eq!(
        tokens_of(body, 3),
        "Literal( two\") Close(]) Arrow(-->) Node(B)"
    );
    for body in [
        "A[\"`one\ntwo`\"] --> B",
        "A -->|\"one\ntwo\"| B",
        "A -- \"one\ntwo\" --> B",
        "subgraph \"one\ntwo\"\nend",
        "subgraph a [\"one\ntwo\"]\nend",
        "A{{\"one\ntwo\"}}:::x & B",
        "A@{\n  label: \"}\n  }\"\n} --> B",
    ] {
        assert_eq!(errors(body), [], "{body}");
    }
    assert_eq!(errors("A[\"one\nB --> C"), [T::MissingClose]);
    assert_eq!(errors("A@{\nB --> C"), [T::MissingClose]);
    assert_eq!(errors("A[one\ntwo]"), [T::MissingClose, T::Unexpected]);
}

#[test]
fn quotes_in_a_label() {
    for label in [
        "\"<b title=\"x\">y</b>\"",
        "\"x\" y",
        "\"say \"x\"\"",
        "<b title=\"x\">y</b>",
    ] {
        assert_eq!(
            tokens(&format!("A[{label}]")),
            format!("Node(A) Open([) Label({label}) Close(])")
        );
    }
    assert_eq!(errors("A[\"\"] -- \"\" --> B"), [T::MissingLabel; 2]);
    assert_eq!(errors("A[say \"x\"]"), [T::Unexpected]);
    // A tag that doesn't end has no attribute.
    assert_eq!(
        tokens("A[\"a <b c=\"x]"),
        "Node(A) Open([) Label(\"a <b c=\"x) Close(])"
    );
    assert_eq!(errors("A[ ]"), []);
}

#[test]
fn subgraphs_nest() {
    assert_eq!(
        tree("A\nsubgraph x\nB\nsubgraph y [Y]\nC\nend\nD\nend\nE\n"),
        "(A)[(subgraph x)(B)[(subgraph y [Y])(C)(end)](D)(end)](E)"
    );
    assert_eq!(
        tree("A; subgraph x; subgraph y\nB\nend; end\nC\n"),
        "[(A; subgraph x; subgraph y)(B)(end; end)](C)"
    );
    assert_eq!(
        tree("subgraph x\nA\nend subgraph y\nB\nend B-->C\n"),
        "[(subgraph x)(A)][(end subgraph y)(B)(end B-->C)]"
    );
    assert_eq!(tree("subgraph x; A; end\nB\n"), "(subgraph x; A; end)(B)");
    for (line, read) in [
        ("one", "Id(one)"),
        ("one [Title]", "Id(one) Open([) Label(Title) Close(])"),
        ("a b[\"T\"]", "Id(a b) Open([) Label(\"T\") Close(])"),
        ("\"one\"", "Id(\"one\")"),
        (
            "\"a b\" [Title]",
            "Id(\"a b\") Open([) Label(Title) Close(])",
        ),
        // Mermaid gives it an ID of its own.
        ("My group", "Label(My group)"),
        ("\"My group\"", "Label(\"My group\")"),
        ("one ", "Label(one)"),
        (" one", "Id(one)"),
        (" one [T]", "Id(one) Open([) Label(T) Close(])"),
        ("one%%{a: b}%%", "Id(one) Comment(%%{a: b}%%)"),
        ("\"one\" ", "Label(\"one\")"),
    ] {
        let line = format!("subgraph {line}");
        assert_eq!(tokens(&line), format!("Block(subgraph) {read}"));
        assert_eq!(errors(&(line + "\nend")), []);
    }
    for body in ["subgraph\nA\nend", "subgraph;A;end"] {
        assert_eq!(errors(body), []);
    }
}

#[test]
fn a_subgraph_can_have_some_keywords_in_its_name() {
    for name in [
        "class",
        "My style",
        "The graph - part 1",
        "End",
        "Weekend",
        "The end of it",
        "defaults",
        "On-call team",
        "R & D",
    ] {
        assert_eq!(errors(&format!("subgraph {name}\nend")), [], "{name}");
    }
    // An `end` also takes the line ending after it.
    assert_eq!(errors("subgraph Back end; A\nend"), []);
    assert_eq!(errors("subgraph end [Title]\nend"), []);
    for name in [
        "Back end",
        "end ",
        "On call",
        "click here",
        "My default",
        "_top",
        "a:::hot",
        "a -- b",
        "a--b",
        "a [/b]",
        "a, b",
    ] {
        assert_eq!(
            errors(&format!("subgraph {name}\nend")),
            [T::Unexpected],
            "{name}"
        );
    }
}

#[test]
fn many_subgraphs_can_be_open() {
    let nested = |n: usize| "subgraph x\n".repeat(n) + "A -->\n" + &"end\n".repeat(n);
    for n in [50, 255] {
        assert_eq!(errors(&nested(n)), [T::MissingId], "{n}");
        assert_eq!(tree(&nested(n)).matches('[').count(), n);
    }
    // Nothing is known below a deeper one, so there are no errors either.
    assert_eq!(errors(&nested(256)), []);
}

#[test]
fn other_statements() {
    for (line, read) in [
        ("direction TB", "Keyword(direction) Value(TB)"),
        (
            "class A,B hot",
            "Keyword(class) Reference(A) Comma(,) Reference(B) Value(hot)",
        ),
        (
            "classDef a,b fill:#f9f,stroke-width:2px",
            "Keyword(classDef) Value(a) Comma(,) Value(b) Value(fill:#f9f,stroke-width:2px)",
        ),
        (
            "style A fill:#fff;",
            "Keyword(style) Reference(A) Value(fill:#fff) Separator(;)",
        ),
        (
            "linkStyle 0,1 stroke:red",
            "Keyword(linkStyle) Value(0,1) Value(stroke:red)",
        ),
        (
            "click A \"https://a.example/;b\" _blank",
            "Keyword(click) Reference(A) Value(\"https://a.example/;b\" _blank)",
        ),
        (
            "click A,B \"x\"",
            "Keyword(click) Reference(A) Comma(,) Reference(B) Value(\"x\")",
        ),
        (
            "click A call f(1)",
            "Keyword(click) Reference(A) Value(call f(1))",
        ),
    ] {
        assert_eq!(tokens(line), read);
        assert_eq!(kinds(line), [Directive], "{line}");
        assert_eq!(errors(line), [], "{line}");
    }
    for line in ["accTitle: a; b", "accDescr : a --> b", "accDescr { a }"] {
        assert_eq!(tokens(line), format!("Literal({line})"));
        assert_eq!(kinds(line), [Trivia]);
    }
    let body = "accDescr {\nA -->\n} A --> B";
    assert_eq!(kinds(body), [Trivia; 3]);
    assert_eq!(errors(body), []);
}

#[test]
fn comments() {
    assert_eq!(kinds("%% A[x\nA\n  %%{a: {}}%%"), [Trivia, Nodes, Trivia]);
    assert_eq!(
        kinds("A %%{init: {\n  A[x\n}}%%\nB"),
        [Nodes, Trivia, Trivia, Nodes]
    );
    // A directive leaves what it is in as it was.
    let directive = "%%{init: {\n\"a\": \"b}\"\n}}%%";
    for (open, close) in [
        ("A[\"one", "two\"] --> B"),
        ("A -- \"one", "two\" --> B"),
        ("A[\"`one", "two`\"] --> B"),
        ("A@{ a: \"x", "\"} --> B"),
        ("accDescr {", "} A --> B"),
        ("A -->", "B"),
    ] {
        for body in [
            format!("{open}\n{directive}\n{close}"),
            format!("{open} {directive}\n{close}"),
        ] {
            assert_eq!(errors(&body), [], "{body}");
            assert!(tokens_of(&body, body.lines().count()).ends_with("Node(B)"));
        }
    }
    assert_eq!(tokens("A%%{a: b}%%"), "Node(A) Comment(%%{a: b}%%)");
    // After one that closes on its line, nothing else of the line is read.
    for (line, found) in [
        ("A -->", T::MissingId),
        ("A -->|x|", T::MissingId),
        ("A &", T::MissingId),
        ("A --> B &", T::MissingId),
        ("class", T::MissingTarget),
        ("class A", T::MissingValue),
        ("style A", T::MissingValue),
        ("click A", T::MissingValue),
        ("subgraph a\nend; subgraph", T::MissingId),
    ] {
        let body = format!("{line} %%{{a: b}}%%\nend\n");
        assert_eq!(errors(&body)[0], found, "{body}");
    }
    assert_eq!(errors("A --> %%{a: b}%%\nB"), []);
    assert_eq!(errors("A %%{a: b}%%\n--> B"), []);
    // Mermaid takes a comment only on a line of its own.
    assert_eq!(errors("A --> B %% x"), [T::Unexpected]);
}

#[test]
fn what_mermaid_rejects_is_an_error() {
    for (body, found) in [
        ("A[one) --> B", vec![T::Unexpected]),
        ("A[f(x)] --> B", vec![T::Unexpected]),
        ("A[x]] --> B", vec![T::Unexpected]),
        ("A(x", vec![T::MissingClose]),
        ("A[/x]", vec![T::Unexpected]),
        ("A [x]", vec![T::Unexpected]),
        ("A:::", vec![T::MissingValue]),
        ("A B", vec![T::Unexpected]),
        ("A &B", vec![T::Unexpected]),
        ("A -> B", vec![T::Unexpected]),
        ("A --", vec![T::MissingArrow]),
        ("A -- x", vec![T::MissingArrow]),
        ("A e1@", vec![T::MissingArrow]),
        ("A -->|| B", vec![T::MissingLabel]),
        ("A -->|x B", vec![T::MissingClose]),
        ("A -. v1.2 .-> B", vec![T::Unexpected]),
        ("A == a=b ==> B", vec![T::Unexpected]),
        ("A -- a -- b --> B", vec![T::Unexpected]),
        // A keyword can't be a node, also after the first part of an ID.
        ("A --> end", vec![T::Unexpected]),
        ("A --> class", vec![T::Unexpected]),
        ("A --> click", vec![T::Unexpected]),
        ("A --> a:end", vec![T::Unexpected]),
        ("graph", vec![T::Unexpected]),
        ("direction XX", vec![T::Unexpected]),
        ("end", vec![T::Unexpected]),
        // Mermaid takes one without a name, but not with a space after it.
        ("subgraph", vec![T::MissingClose]),
        ("subgraph \nend", vec![T::MissingId]),
        ("subgraph [T]\nend", vec![T::MissingId]),
        ("subgraph x", vec![T::MissingClose]),
        ("subgraph x (y)\nend", vec![T::Unexpected]),
        ("class", vec![T::MissingTarget]),
        ("class A", vec![T::MissingValue]),
        ("class A, B hot", vec![T::Unexpected]),
        ("style A", vec![T::MissingValue]),
        ("classDef", vec![T::MissingValue]),
        ("click A", vec![T::MissingValue]),
    ] {
        assert_eq!(errors(body), found, "{body}");
    }
    assert_eq!(kinds("end\nA --> end"), [Error, Nodes]);
}

#[test]
fn an_unfinished_line_affects_no_other() {
    let after = "\nsubgraph x\n  B --> C\nend\n";
    let clean = tree(&after[1..]);
    for full in [
        "  A[Start here]:::hot -->|yes, now| D((x))",
        "  A{{Start}} -. text .-> D & E",
        "  class A,B hot",
        "  style A fill:#fff",
    ] {
        for n in 3..full.len() {
            let body = full[..n].to_string() + after;
            assert!(tree(&body).ends_with(&clean), "{body}");
            assert!(errors(&body).len() <= 2, "{body}");
        }
    }
}
