use textify_markdown::{Markdown, MarkdownSyntax, MarkdownToken};
use textify_syntax::Document;

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
/// One row per line: its kind and its text.
#[cfg(feature = "yaml")]
fn rows(s: &str) -> String {
    let d = Document::new(Markdown, &u(s));
    let mut out = String::new();
    for i in 0..d.line_count() {
        let line = d.line(i).unwrap().1;
        let text = String::from_utf16_lossy(&line.source);
        out += format!("{:?} {}", line.syntax.kind, text.trim()).trim_end();
        out += "\n"
    }
    out
}
fn kinds(s: &str) -> Vec<MarkdownSyntax> {
    let d = Document::new(Markdown, &u(s));
    (0..d.line_count())
        .map(|i| d.line(i).unwrap().1.syntax.kind)
        .collect()
}
use MarkdownSyntax::{
    Code, Delimiter, Fence, Heading, Paragraph, Rule, SetextHeading, Trivia, Underline,
};

#[cfg(feature = "yaml")]
#[test]
fn frontmatter_is_yaml() {
    let source = "---\ntitle: Notes\ntags:\n  - a\n# note\n```\ntext: |\n  # Heading\n---\n# Heading\ntext\n";
    let expected = "\
Delimiter ---
Yaml(Entry) title: Notes
Yaml(Entry) tags:
Yaml(Item) - a
Yaml(Trivia) # note
Yaml(Unknown) ```
Yaml(Entry) text: |
Yaml(Text) # Heading
Delimiter ---
Heading # Heading
Paragraph text
";
    assert_eq!(rows(source), expected);
    let d = Document::new(Markdown, &u(source));
    let item = d.line(3).unwrap().1;
    assert_eq!(item.syntax.level, 2);
    use textify_yaml::YamlToken as Y;
    assert_eq!(
        item.tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
        [Y::Indent, Y::Dash, Y::Space, Y::Scalar, Y::Eol].map(MarkdownToken::Yaml)
    );
}
#[cfg(not(feature = "yaml"))]
#[test]
fn without_yaml_frontmatter_is_kept_as_written() {
    let source = "---\ntitle: Notes\n# note\n```\n\n---\n# Heading\n";
    assert_eq!(
        kinds(source),
        [Delimiter, Code, Code, Code, Trivia, Delimiter, Heading]
    );
    // A fence keeps its lines the same way.
    assert_eq!(kinds("```\n# note\n\n```\n"), [Fence, Code, Trivia, Fence]);
}
#[test]
fn frontmatter_opens_on_the_first_line_only() {
    assert_eq!(
        kinds("text\n---\ntitle: Notes\n---\n"),
        [SetextHeading, Underline, SetextHeading, Underline]
    );
    assert_eq!(kinds("\n---\n# Heading\n"), [Trivia, Rule, Heading]);
    for (open, kind) in [
        ("----", Rule),
        ("--- a", Paragraph),
        (" ---", Rule),
        ("--", Paragraph),
    ] {
        assert_eq!(
            kinds(&format!("{open}\n# Heading\n---\n")),
            [kind, Heading, Rule],
            "{open:?}"
        );
    }
    for open in ["---", "--- \t", "---\r"] {
        let kinds = kinds(&format!("{open}\n# note\n---\n# Heading\n"));
        assert_eq!(kinds[0], Delimiter, "{open:?}");
        assert_ne!(kinds[1], Heading, "{open:?}");
        assert_eq!(kinds[2..], [Delimiter, Heading], "{open:?}");
    }
}
#[test]
fn frontmatter_needs_a_line_that_closes_it() {
    for source in ["---\n# Heading\n", "\u{feff}--- \n# Heading\n----\n"] {
        assert_eq!(kinds(source)[..2], [Rule, Heading], "{source:?}")
    }
    assert_eq!(kinds("---"), [Rule]);
    // The first such line closes it, whatever is above.
    for close in ["---", "---\t \r"] {
        let kinds = kinds(&format!("---\n# note\n\n{close}\n# Heading\n---\n"));
        assert_eq!((kinds[0], kinds[3]), (Delimiter, Delimiter), "{close:?}");
        assert_eq!(kinds[4..], [Heading, Rule], "{close:?}");
    }
}
#[test]
fn closing_frontmatter_reads_no_line_below_it_again() {
    let body = "# Heading\n\ntext\n".repeat(1000);
    let open = Document::new(Markdown, &u(&format!("---\na: 1\n--\n{body}")));
    let at = "---\na: 1\n--".len();
    let closed = open.edit(at..at, &u("-")).unwrap();
    assert_eq!(closed.line(0).unwrap().1.syntax.kind, Delimiter);
    assert_eq!(closed.rebuilt, 3);
    let again = closed.edit(at..at + 1, &[]).unwrap();
    assert_eq!(again.line(0).unwrap().1.syntax.kind, Rule);
    assert_eq!(again.rebuilt, 3);
}
#[test]
fn a_byte_order_mark_is_skipped_only_at_the_start() {
    let front = kinds("---\na: 1\n---\n# Heading\n");
    assert_eq!(kinds("\u{feff}---\na: 1\n---\n# Heading\n"), front);
    assert_eq!(front[0], Delimiter);
    assert_eq!(kinds("\u{feff}"), [Trivia]);
    for source in ["\u{feff}\u{feff}# a", " \u{feff}# a"] {
        assert_eq!(kinds(source), [Paragraph], "{source:?}")
    }
    assert_eq!(kinds("\n\u{feff}# a"), [Trivia, Paragraph]);
    assert_eq!(
        kinds("---\n---\n\u{feff}# a"),
        [Delimiter, Delimiter, Paragraph]
    );
}
#[test]
fn frontmatter_does_not_open_again() {
    assert_eq!(
        kinds("---\n---\n---\n# Heading\n---\n"),
        [Delimiter, Delimiter, Rule, Heading, Rule]
    );
}
#[test]
fn dashes_inside_a_fence_are_code() {
    assert_eq!(
        kinds("```\n---\ntext\n---\n```\n"),
        [Fence, Code, Code, Code, Fence]
    );
}
#[cfg(feature = "mermaid")]
#[test]
fn a_mermaid_fence_reads_its_own_frontmatter() {
    use textify_mermaid::MermaidSyntax as M;
    let source = "---\ntitle: Notes\n---\n# Plan\n```mermaid\n---\ntitle: Plan\n---\nmindmap\n  root\n```\ntext\n```mermaid\n---\nmindmap\n  root\n```\n```mermaid\nmindmap\n---\n```\n---\n";
    let kinds = kinds(source);
    let guest = |kinds: &[M]| {
        kinds
            .iter()
            .map(|&k| MarkdownSyntax::Guest(k))
            .collect::<Vec<_>>()
    };
    assert_eq!(kinds[3..5], [Heading, Fence]);
    assert_eq!(kinds[5], MarkdownSyntax::Guest(M::Delimiter));
    assert_eq!(kinds[7..10], guest(&[M::Delimiter, M::Header, M::Item]));
    assert_eq!(kinds[10..13], [Fence, Paragraph, Fence]);
    // The second diagram never closes its frontmatter, and the third has none.
    assert_eq!(kinds[13], MarkdownSyntax::Guest(M::Delimiter));
    assert_eq!(kinds[16..18], [Fence, Fence]);
    assert_eq!(kinds[18..20], guest(&[M::Header, M::Item]));
    assert_eq!(kinds[20..], [Fence, Rule]);
    // What a diagram reads inside its frontmatter is up to `textify-mermaid`,
    // which has YAML whenever this crate does, and may have it without.
    #[cfg(feature = "yaml")]
    {
        use textify_yaml::YamlSyntax::Entry;
        assert_eq!(kinds[1], MarkdownSyntax::Yaml(Entry));
        assert_eq!(kinds[6], MarkdownSyntax::Guest(M::Yaml(Entry)));
    }
    #[cfg(not(feature = "yaml"))]
    assert_eq!(kinds[1], Code);
}
#[cfg(feature = "mermaid")]
#[test]
fn a_fence_ends_inside_frontmatter_that_is_never_closed() {
    use textify_mermaid::MermaidSyntax as M;
    let kinds = kinds("```mermaid\n---\ntitle: |\n  text\n```\ntext\n");
    assert_eq!(kinds[1], MarkdownSyntax::Guest(M::Delimiter));
    assert_eq!(kinds[4..], [Fence, Paragraph]);
}
#[test]
fn the_source_is_kept_exactly() {
    let source =
        "---\r\ntitle: \"é\" \r\n\tx\r\n---  \r\n# H\r\n```mermaid\n---\nk: v\n---\nmindmap\n```";
    let mut unpaired = u(source);
    unpaired.insert(0, 0xdfff);
    unpaired.insert(12, 0xd800);
    for text in [u(source), unpaired] {
        let d = Document::new(Markdown, &text);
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
    for (i, kind) in MarkdownToken::ALL.iter().enumerate() {
        assert_eq!(kind.id() as usize, i)
    }
    assert_eq!(MarkdownToken::Dashes.id(), 6);
    #[cfg(feature = "mermaid")]
    let mermaid = textify_mermaid::MermaidToken::ALL.len();
    #[cfg(not(feature = "mermaid"))]
    let mermaid = 0;
    let yaml = 23 * usize::from(cfg!(feature = "yaml"));
    assert_eq!(MarkdownToken::ALL.len(), 35 + mermaid + yaml);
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
                MarkdownToken::Yaml(d.kind),
                d.range.start + 4..d.range.end + 4,
            )
        })
        .collect();
    let hosted: Vec<_> = Document::new(Markdown, &u(&format!("---\n{yaml}---\n# H\n")))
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
#[cfg(feature = "yaml")]
#[test]
fn a_mistake_stays_in_the_frontmatter() {
    let body = "# Heading\n\"text\n[a\n```\ncode\n```\n";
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
        let errors = Document::new(Markdown, &u(&source)).diagnostics();
        assert!(!errors.is_empty(), "{yaml:?}");
        for e in errors {
            assert!(e.range.end <= source.find("---\n#").unwrap(), "{yaml:?}")
        }
    }
}
