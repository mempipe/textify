use textify_mermaid::{Mermaid, MermaidSyntax, MermaidToken};
use textify_syntax::{Document, Green, Kind};

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn doc(s: &str) -> Document<Mermaid> {
    Document::new(Mermaid, &u(s))
}
/// One row per line: two spaces for each branch it is inside, then its kind and its text.
fn outline(s: &str) -> String {
    fn walk(g: &Green<Mermaid>, depth: usize, out: &mut String) {
        if let Kind::Node(kind) = g.kind() {
            let text = String::from_utf16_lossy(g.text().unwrap());
            let row = format!("{}{kind:?} {}", "  ".repeat(depth), text.trim());
            return out.push_str(&(row.trim_end().to_owned() + "\n"));
        }
        for i in 0..g.child_count() {
            let inside = g.kind() == Kind::Branch && i > 0;
            walk(&g.child(i).unwrap().1, depth + usize::from(inside), out)
        }
    }
    let mut out = String::new();
    walk(doc(s).green(), 0, &mut out);
    out
}
/// The tokens of one line, without its line ending.
fn tokens(s: &str, line: usize) -> String {
    let d = doc(s);
    let line = d.line(line).unwrap().1;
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
}
fn kinds(s: &str) -> Vec<MermaidSyntax> {
    let d = doc(s);
    (0..d.line_count())
        .map(|i| d.line(i).unwrap().1.syntax.kind)
        .collect()
}
use MermaidSyntax::{Delimiter, Header, Item, Trivia};

const FRONT: &str = "---\ntitle: Plan\nconfig:\n  theme: dark # note\n  list:\n    - a\n---\n";

#[test]
fn the_diagram_is_the_same_behind_frontmatter() {
    let source = "mindmap\n  root((Plan))\n    a\n      b\n    %% note\n    c[C]\n";
    let diagram = outline(source);
    assert_eq!(
        diagram,
        "Header mindmap\nItem root((Plan))\n  Item a\n    Item b\n      Trivia %% note\n  Item c[C]\n"
    );
    let both = outline(&format!("{FRONT}{source}"));
    let rows: Vec<_> = both.lines().collect();
    assert_eq!(rows[0], "Delimiter ---");
    assert_eq!(rows[6], "Delimiter ---");
    assert_eq!(rows[7..].join("\n") + "\n", diagram);
}
#[cfg(feature = "yaml")]
#[test]
fn frontmatter_is_yaml() {
    let expected = "\
Delimiter ---
Yaml(Entry) title: Plan
Yaml(Entry) config:
Yaml(Entry) theme: dark # note
Yaml(Entry) list:
Yaml(Item) - a
Delimiter ---
";
    assert_eq!(outline(FRONT), expected);
    // Frontmatter lines are rows in order. The indentation of each is its level.
    let d = doc(FRONT);
    let levels: Vec<_> = (0..7).map(|i| d.line(i).unwrap().1.syntax.level).collect();
    assert_eq!(levels, [0, 0, 0, 2, 2, 4, 0]);
    assert_eq!(
        tokens(FRONT, 3),
        "Yaml(Indent)(  ) Yaml(Key)(theme) Yaml(Colon)(:) Yaml(Space)( ) Yaml(Scalar)(dark) \
         Yaml(Space)( ) Yaml(Comment)(# note)"
    );
    assert_eq!(tokens(FRONT, 0), "Dashes(---)");
}
#[cfg(not(feature = "yaml"))]
#[test]
fn without_yaml_frontmatter_is_kept_as_written() {
    let source = "---\ntitle: Plan\n  mindmap\n\n---\nmindmap\n  root\n";
    assert_eq!(
        kinds(source),
        [Delimiter, Trivia, Trivia, Trivia, Delimiter, Header, Item]
    );
    assert_eq!(tokens(source, 1), "Literal(title: Plan)");
    assert_eq!(tokens(source, 2), "Literal(  mindmap)");
}
#[test]
fn a_line_inside_frontmatter_is_never_the_header() {
    let source = "---\ntitle: |\n  mindmap\nkey:\n  mindmap\nmindmap: 1\n---\nmindmap\n  root\n";
    let kinds = kinds(source);
    assert_eq!(kinds[6..], [Delimiter, Header, Item]);
    assert!(!kinds[..6].contains(&Header));
    #[cfg(feature = "yaml")]
    {
        use textify_yaml::YamlSyntax::{Entry, Text, Value};
        let yaml = [Entry, Text, Entry, Value, Entry].map(MermaidSyntax::Yaml);
        assert_eq!(kinds[1..6], yaml)
    }
}
#[test]
fn only_a_delimiter_ends_frontmatter() {
    // Mermaid accepts each of these as frontmatter, with its `mindmap` line inside a value.
    for (front, lines) in [
        ("{title:\nmindmap\n}\n", 3),
        ("  {config:\n{},\ntitle:\nmindmap\n}\n", 5),
        ("title: \"a\nmindmap\nb\"\n", 3),
        ("|\nmindmap\n", 2),
        ("mindmap\n", 1),
    ] {
        let kinds = kinds(&format!("---\n{front}---\nmindmap\n  root\n"));
        assert_eq!(kinds[lines + 1..], [Delimiter, Header, Item], "{front}");
        assert!(!kinds[..=lines].contains(&Header), "{front}");
    }
}
#[test]
fn frontmatter_that_is_never_closed_takes_the_rest() {
    let kinds = kinds("---\ntitle: Plan\nmindmap\n  root\n");
    assert_eq!(kinds[0], Delimiter);
    assert!(!kinds.contains(&Header) && !kinds.contains(&Item));
}
#[test]
fn frontmatter_opens_on_the_first_line_only() {
    assert_eq!(kinds("mindmap\n---\n  root\n"), [Header, Item, Item]);
    assert_eq!(
        kinds("\n---\ntitle: Plan\n---\nmindmap\n"),
        [Trivia, Header, Trivia, Trivia, Trivia]
    );
    assert_eq!(kinds("%% note\n---\n")[1], Header);
    // Nor does it open again after it has closed.
    assert_eq!(
        kinds("---\n---\n---\ntitle: Plan\nmindmap\n"),
        [Delimiter, Delimiter, Header, Trivia, Trivia]
    );
}
#[test]
fn a_delimiter_is_three_dashes_alone_on_the_line() {
    for open in ["---", "--- \t", "---\r"] {
        let source = format!("{open}\n# note\n---\nmindmap\n");
        assert_eq!(kinds(&source)[2..], [Delimiter, Header], "{open:?}");
    }
    for open in ["----", "--- a", " ---", "--", "\u{feff}---"] {
        let source = format!("{open}\ntitle: Plan\n---\nmindmap\n");
        assert_eq!(kinds(&source)[..3], [Header, Trivia, Trivia], "{open:?}");
    }
    // The closing line follows the same rule.
    for close in ["----", "--- a", " ---", "..."] {
        let source = format!("---\n{close}\n---\nmindmap\n");
        let kinds = kinds(&source);
        assert_ne!(kinds[1], Delimiter, "{close:?}");
        assert_eq!(kinds[2..], [Delimiter, Header], "{close:?}");
    }
}
#[test]
fn a_literal_block_is_not_frontmatter() {
    assert_eq!(
        kinds("mindmap\n  root\n~~~\n---\nmindmap\n~~~\n  a\n"),
        [Header, Item, Trivia, Trivia, Trivia, Trivia, Item]
    );
    assert_eq!(tokens("~~~\n---\n", 1), "Literal(---)");
}
#[test]
fn the_source_is_kept_exactly() {
    let source = "---\r\ntitle: \"é\" \r\n\tx\r\n---  \r\nmindmap\r\n  root";
    // The same text between two unpaired surrogates, the second inside frontmatter.
    let mut unpaired = u(source);
    unpaired.insert(0, 0xdfff);
    unpaired.insert(12, 0xd800);
    for text in [u(source), unpaired] {
        let d = Document::new(Mermaid, &text);
        let mut out = vec![];
        for leaf in d.red().leaves() {
            out.extend_from_slice(leaf.green().text().unwrap())
        }
        assert_eq!(out, text);
    }
}
#[test]
fn every_kind_has_its_place_in_the_table() {
    use textify_syntax::TokenKind;
    for (i, kind) in MermaidToken::ALL.iter().enumerate() {
        assert_eq!(kind.id() as usize, i)
    }
    assert_eq!(MermaidToken::Dashes.id(), 10);
    assert_eq!(
        MermaidToken::ALL.len(),
        43 + 23 * usize::from(cfg!(feature = "yaml"))
    );
}
#[cfg(feature = "yaml")]
#[test]
fn frontmatter_reports_the_errors_yaml_reports() {
    use textify_syntax::TokenKind;
    use textify_yaml::Yaml;
    // One of each error. The last isn't closed when the frontmatter is.
    let yaml =
        "title: \"Plan\" b\na: x: y\nb: @c\nc: \"\\q\"\n  d: 1\nname\ne: [a\nf: [a, \"b\n  c\n";
    let alone: Vec<_> = Document::new(Yaml, &u(yaml))
        .diagnostics()
        .into_iter()
        .map(|d| {
            (
                MermaidToken::Yaml(d.kind),
                d.range.start + 4..d.range.end + 4,
            )
        })
        .collect();
    let hosted: Vec<_> = doc(&format!("---\n{yaml}---\nmindmap\n  root\n"))
        .diagnostics()
        .into_iter()
        .map(|d| (d.kind, d.range))
        .collect();
    assert_eq!(hosted, alone);
    let mut found: Vec<_> = hosted.iter().map(|(k, _)| k.id()).collect();
    found.sort();
    found.dedup();
    assert_eq!(found.len(), 7, "{hosted:?}");
}

#[test]
fn a_lone_carriage_return_can_hide_a_closing_delimiter() {
    let d = doc("---\ntitle: ok\n---\rmindmap\nroot");
    assert!(d.diagnostics().is_empty());
}
#[cfg(feature = "yaml")]
#[test]
fn a_mistake_stays_in_the_frontmatter() {
    let body = "mindmap\n  root\n    a[A]\n";
    let below = kinds(body);
    for yaml in [
        "a: \"b",
        "a: [b",
        "a: {b: \"c",
        "a: b: c",
        "  a: 1\nb: @",
        "a: 'b\n\n  c",
    ] {
        let source = format!("---\n{yaml}\n---\n{body}");
        let kinds = kinds(&source);
        let close = yaml.lines().count() + 1;
        assert_eq!(kinds[close], Delimiter, "{yaml:?}");
        assert_eq!(kinds[close + 1..], below, "{yaml:?}");
        let errors = doc(&source).diagnostics();
        assert!(!errors.is_empty(), "{yaml:?}");
        for e in errors {
            assert!(
                e.range.end <= source.find("---\nmindmap").unwrap(),
                "{yaml:?}"
            )
        }
    }
}
