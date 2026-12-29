//! Sequence diagrams. Whether Mermaid 13.0.0 accepts each source was checked
//! with its parser, and so were the participants and texts it reads.
use MermaidSyntax::{Block, Directive, Error, Message, Note, Participant, Section, Trivia};
use MermaidToken as T;
use textify_mermaid::{Mermaid, MermaidSyntax, MermaidToken};
use textify_syntax::{Document, Kind};

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn diagram(body: &str) -> Document<Mermaid> {
    Document::new(Mermaid, &u(&format!("sequenceDiagram\n{body}")))
}
/// The kind of each line after the header.
fn kinds(body: &str) -> Vec<MermaidSyntax> {
    let d = diagram(body);
    (1..d.line_count())
        .map(|i| d.line(i).unwrap().1.syntax.kind)
        .collect()
}
/// The tokens of a line, without space and its line ending.
fn tokens_of(body: &str, line: usize) -> String {
    let d = diagram(body);
    let row = d.line(line).unwrap().1;
    let mut at = 0;
    let mut out = vec![];
    for t in row.tokens.iter() {
        let piece = String::from_utf16_lossy(&row.source[at..at + t.width]);
        at += t.width;
        if !matches!(t.kind, T::Eol | T::Space | T::Indent) {
            out.push(format!("{:?}({piece})", t.kind))
        }
    }
    out.join(" ")
}
fn tokens(line: &str) -> String {
    tokens_of(line, 1)
}
/// The kinds of the errors in a diagram.
fn errors(body: &str) -> Vec<MermaidToken> {
    let d = diagram(body);
    d.diagnostics().iter().map(|d| d.kind).collect()
}
/// The lines after the header, each in parentheses, with brackets around a branch.
fn tree(body: &str) -> String {
    let source = u(&format!("sequenceDiagram\n{body}"));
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
fn a_message_has_its_parts() {
    assert_eq!(
        tokens("  Web App->>+API: Save it"),
        "Reference(Web App) Arrow(->>) Mark(+) Reference(API) Colon(:) Label(Save it)"
    );
    assert_eq!(
        tokens("A () -->> () B:"),
        "Reference(A) Mark(()) Arrow(-->>) Mark(()) Reference(B) Colon(:)"
    );
    // Hyphens and brackets can be in a name.
    assert_eq!(
        tokens("web-app-->>a(b)/c : x: y"),
        "Reference(web-app) Arrow(-->>) Reference(a(b)/c) Colon(:) Label(x: y)"
    );
    for body in ["A->>B:", "A->>B: hi", "A->>-B: <br/>", "é->>用户: 🔥"] {
        assert_eq!(kinds(body), [Message], "{body}");
        assert_eq!(errors(body), [], "{body}");
    }
}

/// After an arrow, a `-` always deactivates the sender.
#[test]
fn a_name_after_a_mark_can_start_as_an_arrow_does() {
    for line in ["A-->>-xB: hi", "A-->>- xB: hi"] {
        assert_eq!(
            tokens(line),
            "Reference(A) Arrow(-->>) Mark(-) Reference(xB) Colon(:) Label(hi)"
        );
    }
}

/// `links` is a keyword only before what can be a participant.
#[test]
fn a_menu_keyword_can_be_a_participant() {
    for name in ["links", "Link", "properties", "details"] {
        assert_eq!(
            tokens(&format!("{name}->>B: x")),
            format!("Reference({name}) Arrow(->>) Reference(B) Colon(:) Label(x)")
        );
        assert_eq!(errors(&format!("A->>{name}: x\nNote over {name}: x")), []);
        let menu = format!("{name} A: x");
        assert_eq!(tokens(&menu), format!("Literal({menu})"));
    }
}

#[test]
fn every_arrow_is_read() {
    for arrow in [
        "->", "-->", "->>", "-->>", "<<->>", "<<-->>", "-x", "--x", "-)", "--)", "-|\\", "--|\\",
        "-|/", "--|/", "/|-", "/|--", "\\|-", "\\|--", "-\\\\", "--\\\\", "-//", "--//", "//-",
        "//--", "\\\\-", "\\\\--",
    ] {
        assert_eq!(
            tokens(&format!("A{arrow}B: hi")),
            format!("Reference(A) Arrow({arrow}) Reference(B) Colon(:) Label(hi)")
        );
        assert_eq!(errors(&format!("A{arrow}")), [T::MissingTarget], "{arrow}");
    }
}

#[test]
fn a_participant_has_a_name_and_a_label() {
    assert_eq!(
        tokens("participant W as Web app"),
        "Participant(participant) Id(W) Keyword(as) Label(Web app)"
    );
    assert_eq!(errors("participant W as\nW->>A: x"), []);
    // A `#` is in the name, unless a character that can't be follows it.
    assert_eq!(tokens("actor W # web"), "Participant(actor) Id(W # web)");
    assert_eq!(
        tokens("actor W # a # web: app"),
        "Participant(actor) Id(W # a) Comment(# web: app)"
    );
    assert_eq!(
        tokens("actor W#58; # b, c"),
        "Participant(actor) Id(W#58;) Comment(# b, c)"
    );
    // Without a label, a name can hold spaces.
    assert_eq!(tokens("ACTOR Web app"), "Participant(ACTOR) Id(Web app)");
    assert_eq!(
        tokens("create participant C"),
        "Participant(create) Participant(participant) Id(C)"
    );
    assert_eq!(
        tokens("participant D@{ \"type\": \"queue\" } as Jobs"),
        "Participant(participant) Id(D) Literal(@{ \"type\": \"queue\" }) Keyword(as) Label(Jobs)"
    );
    // Settings can follow a space, and any name without one.
    assert_eq!(
        tokens("participant web-app @{ }"),
        "Participant(participant) Id(web-app) Literal(@{ })"
    );
    assert_eq!(errors("participant A=B@{ }"), []);
    let body = "participant D@{\n  \"type\": \"queue\"\n} as Jobs\nA->>D: hi";
    assert_eq!(kinds(body), [Participant, Trivia, Trivia, Message]);
    assert_eq!(errors(body), []);
    assert_eq!(tokens_of(body, 3), "Literal(}) Keyword(as) Label(Jobs)");
    assert_eq!(errors("participant D@{\nA->>D: hi"), [T::MissingClose]);
}

#[test]
fn a_note_has_its_place_and_participants() {
    assert_eq!(
        tokens("Note over A,B: Both"),
        "Note(Note) Keyword(over) Reference(A) Comma(,) Reference(B) Colon(:) Label(Both)"
    );
    assert_eq!(
        tokens("note left of A: x"),
        "Note(note) Keyword(left of) Reference(A) Colon(:) Label(x)"
    );
    assert_eq!(kinds("note right of A: x"), [Note]);
}

#[test]
fn other_statements() {
    assert_eq!(tokens("activate A"), "Keyword(activate) Reference(A)");
    assert_eq!(tokens("destroy A"), "Keyword(destroy) Reference(A)");
    assert_eq!(
        tokens("autonumber 10 5"),
        "Keyword(autonumber) Value(10) Value(5)"
    );
    assert_eq!(tokens("autonumber off"), "Keyword(autonumber) Value(off)");
    assert_eq!(tokens("title: Plan"), "Keyword(title) Colon(:) Value(Plan)");
    assert_eq!(kinds("title Plan\nautonumber"), [Directive, Directive]);
    // It is a participant when no value follows.
    assert_eq!(kinds("title->>B: x"), [Message]);
    assert_eq!(errors("A->>title: # c\ntitle #x->>B: y\nA->>title:"), []);
    for text in [
        "accTitle: a; b",
        "accDescr: # a",
        "accDescr { a }",
        "links A: {\"a\": \"b\"}",
        "link A: x @ y",
        "properties A: {}",
        "details A: x",
    ] {
        assert_eq!(tokens(text), format!("Literal({text})"));
        assert_eq!(kinds(text), [Trivia]);
    }
    assert_eq!(
        kinds("accDescr {\nA->>\n%% }\n}\nA->>B: x"),
        [Trivia, Trivia, Trivia, Trivia, Message]
    );
    assert_eq!(kinds("accDescr {\na } A->>B: x"), [Trivia; 2]);
}

#[test]
fn several_statements_on_a_line() {
    assert_eq!(
        tokens("A->>B: one; B->>A: two"),
        "Reference(A) Arrow(->>) Reference(B) Colon(:) Label(one) Separator(;) \
         Reference(B) Arrow(->>) Reference(A) Colon(:) Label(two)"
    );
    assert_eq!(errors("A->>B: one;\n;;\n; A->>B: x"), []);
    assert_eq!(kinds(";\n; A->>B: x"), [Trivia, Message]);
    // An entity holds a `;` and a `#` that end nothing.
    assert_eq!(
        tokens("A#58;->>B: x #quot;y# z; w"),
        "Reference(A#58;) Arrow(->>) Reference(B) Colon(:) Label(x #quot;y) Comment(# z; w)"
    );
}

#[test]
fn comments() {
    for line in ["%% x", "# x", "% x", "A%% x"] {
        assert_eq!(tokens(line), format!("Comment({line})"));
    }
    // Later in a line, `%%` is text.
    assert_eq!(
        tokens("A->>B: x %% y"),
        "Reference(A) Arrow(->>) Reference(B) Colon(:) Label(x %% y)"
    );
    let body = "loop x\n  %%{init: {\n  \"theme\": 1\n  }}%%\n  A->>B: x %%{init: {\n}}%%\nend";
    assert_eq!(
        kinds(body),
        [Block, Trivia, Trivia, Trivia, Message, Trivia, Block]
    );
    assert_eq!(errors(body), []);
}

#[test]
fn blocks_nest() {
    assert_eq!(
        tree("A->>B: 0\nloop x\nA->>B: 1\nopt y\nA->>B: 2\nend\nA->>B: 3\nend\nA->>B: 4\n"),
        "(A->>B: 0)[(loop x)(A->>B: 1)[(opt y)(A->>B: 2)(end)](A->>B: 3)(end)](A->>B: 4)"
    );
    // The parts of a block are branches in it, and its `end` is after them.
    assert_eq!(
        tree("alt x\nA->>B: 1\nelse y\nA->>B: 2\nelse\n%% c\n\nend\n%% d\nA->>B: 3\n"),
        "[(alt x)(A->>B: 1)[(else y)(A->>B: 2)][(else)(%% c)()](end)](%% d)(A->>B: 3)"
    );
    assert_eq!(
        tree("par x\nloop y\nend\nand z\nloop w\nend\nend\n"),
        "[(par x)[(loop y)(end)][(and z)[(loop w)(end)]](end)]"
    );
    assert_eq!(tokens("alt is it so"), "Block(alt) Value(is it so)");
    assert_eq!(
        kinds("par_over x\nand y\nend\ncritical x\noption y\nend"),
        [Block, Section, Block, Block, Section, Block]
    );
}

/// A line is in one place. What it leaves open holds the lines below it, and
/// other blocks and parts on it have no branch of their own.
#[test]
fn blocks_on_one_line() {
    assert_eq!(
        tree("loop x; A->>B: 1; end\nA->>B: 2\n"),
        "(loop x; A->>B: 1; end)(A->>B: 2)"
    );
    assert_eq!(
        tree("A->>B: 1; loop x; opt y\nA->>B: 2\nend; end\nA->>B: 3\n"),
        "[(A->>B: 1; loop x; opt y)(A->>B: 2)(end; end)](A->>B: 3)"
    );
    // What the line closes doesn't hold the lines below it.
    assert_eq!(
        tree("loop x\nA->>B: 1\nend; loop y\nA->>B: 2\nend\n"),
        "[(loop x)(A->>B: 1)][(end; loop y)(A->>B: 2)(end)]"
    );
    assert_eq!(
        tree("alt x\nelse y\nA->>B: 1\nelse z; opt w\nA->>B: 2\nend\nend\n"),
        "[(alt x)[(else y)(A->>B: 1)][(else z; opt w)(A->>B: 2)(end)](end)]"
    );
    assert_eq!(
        tree("alt x\nloop y\nend; else z\nA->>B: 1\nend\n"),
        "[(alt x)[(loop y)][(end; else z)(A->>B: 1)](end)]"
    );
    assert_eq!(
        tree("alt x\nelse y; end\nA->>B: 1\n"),
        "[(alt x)(else y; end)](A->>B: 1)"
    );
    // Mermaid needs no `;` after an `end`.
    assert_eq!(errors("loop x\nend A->>B: 1"), []);
}

#[test]
fn what_mermaid_rejects_is_an_error() {
    for (body, found) in [
        ("A", vec![T::MissingArrow]),
        ("A-", vec![T::Unexpected]),
        ("A->>", vec![T::MissingTarget]),
        ("A->>B", vec![T::MissingColon]),
        ("A->>: x", vec![T::MissingTarget]),
        ("->>B: x", vec![T::MissingTarget]),
        ("A->>B, C: x", vec![T::Unexpected]),
        ("A()->>+B: x", vec![T::MissingTarget, T::Unexpected]),
        ("A->>-)B: x", vec![T::MissingTarget, T::Unexpected]),
        // A keyword or a number can't be a participant.
        ("A->>end: x", vec![T::Unexpected]),
        ("A->>loop: x", vec![T::Unexpected]),
        ("1 ->>B: x", vec![T::Unexpected]),
        ("participant", vec![T::MissingId]),
        ("create A", vec![T::MissingId, T::Unexpected]),
        ("participant A: x", vec![T::Unexpected]),
        ("activate", vec![T::MissingTarget]),
        ("Note", vec![T::MissingValue]),
        ("Note A: x", vec![T::Unexpected]),
        ("Note over: x", vec![T::MissingTarget]),
        ("Note over A", vec![T::MissingColon]),
        ("Note left of A,B: x", vec![T::Unexpected]),
        ("autonumber x", vec![T::Unexpected]),
        ("autonumber 1 2 3", vec![T::Unexpected]),
        ("autonumber off 1", vec![T::Unexpected]),
        // A name with a space can't have settings, and `as` comes after one.
        ("participant a b@{ }", vec![T::Unexpected]),
        ("participant D@{ }as E", vec![T::Unexpected]),
        ("participant D@{ } as: E", vec![T::Unexpected]),
        // Other statements start with these.
        ("A->>title: x", vec![T::Unexpected]),
        ("A->>title: #58;", vec![T::Unexpected]),
        ("A->>accTitle: x", vec![T::Unexpected]),
        ("loop x\nA->>B: x", vec![T::MissingClose]),
        ("end", vec![T::Unexpected]),
        ("else x", vec![T::Unexpected]),
        ("loop x\nelse y\nend", vec![T::Unexpected]),
        ("alt x\nand y\nend", vec![T::Unexpected]),
        ("alt x\nloop y\nelse z\nend\nend", vec![T::Unexpected]),
    ] {
        assert_eq!(errors(body), found, "{body}");
    }
    assert_eq!(kinds("end\nelse x\nA->>"), [Error, Error, Message]);
}

/// Mermaid takes the next line as the title. Textify reads every line on its own.
#[test]
fn a_title_is_on_its_line() {
    assert_eq!(errors("title\nA->>B: x"), [T::MissingValue]);
}

#[test]
fn an_unfinished_line_affects_no_other() {
    let after = "\nloop x\n  A->>B: 1\nend\n";
    let clean = tree(&after[1..]);
    // `participant` isn't here: its first letters are `par`, which opens a block.
    for full in [
        "  actor W as Web app",
        "  W ->>+ API : Save",
        "  Note over W,API: x",
    ] {
        for n in 3..full.len() {
            let body = full[..n].to_string() + after;
            assert!(tree(&body).ends_with(&clean), "{body}");
            assert!(errors(&body).len() <= 2, "{body}");
        }
    }
}

/// Six blocks fit in a line's state. Nothing is known below a deeper one, so
/// there are no errors either.
#[test]
fn below_too_many_blocks_is_text() {
    let nested = |n: usize| "alt x\n".repeat(n) + "else y\nA->>\n" + &"end\n".repeat(n);
    let errors_at = |n| errors(&nested(n));
    assert_eq!(errors_at(6), [T::MissingTarget]);
    assert_eq!(errors_at(7), []);
    assert_eq!(
        tokens_of(&("loop\n".repeat(6) + "end; opt a; loop b; end\nend"), 7),
        "BlockEnd(end) Separator(;) Block(opt) Value(a) Separator(;) Literal(loop b; end)"
    );
    let d = diagram(&nested(7));
    assert_eq!(d.line(6).unwrap().1.syntax.kind, Block);
    assert!((7..d.line_count() - 1).all(|i| d.line(i).unwrap().1.syntax.kind == Trivia));
}
