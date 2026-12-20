//! The tokens and kind of a line in a mindmap's body.
use MermaidSyntax::{Directive, Item, Trivia};
use textify_mermaid::{Mermaid, MermaidSyntax};
use textify_syntax::Document;

#[test]
fn a_line_reads_as_its_parts() {
    for (line, tokens, kind, level) in [
        (
            "a[Docs",
            "Id(a) Open([) Label(Docs) MissingClose()",
            Item,
            0,
        ),
        (
            r#"a["Docs"  "#,
            r#"Id(a) Open([) Label(\"Docs\") MissingClose() Space(  )"#,
            Item,
            0,
        ),
        (
            "::icon()%done",
            "Keyword(::icon() Close()) Label(%done)",
            Item,
            0,
        ),
        (
            r#"a["<b title="] %% "hi""#,
            r#"Id(a) Open([) Label(\"<b title=\") Close(]) Space( ) Comment(%% \"hi\")"#,
            Item,
            0,
        ),
        (
            r#"a["<b title="] %% [query:: "name="]"#,
            r#"Id(a) Open([) Label(\"<b title=\") Close(]) Space( ) Comment(%% [query:: \"name=\"])"#,
            Item,
            0,
        ),
        (
            r#"a["<b title="] %% " x="] %% hi >"#,
            r#"Id(a) Open([) Label(\"<b title=\"] %% \" x=\") Close(]) Space( ) Comment(%% hi >)"#,
            Item,
            0,
        ),
        (
            r#"a["<b title="]::icon() %% note"#,
            r#"Id(a) Open([) Label(\"<b title=\") Close(]) Keyword(::icon() Close()) Space( ) Comment(%% note)"#,
            Item,
            0,
        ),
        (
            r#"a["<b title="abc""] %% >"#,
            r#"Id(a) Open([) Label(\"<b title=\"abc\"\") Close(]) Space( ) Comment(%% >)"#,
            Item,
            0,
        ),
        (
            r#"a["<b title="abc""""] %% >"#,
            r#"Id(a) Open([) Label(\"<b title=\"abc\"\") Literal(\"\") Close(]) Space( ) Comment(%% >)"#,
            Item,
            0,
        ),
        (
            r#"a["x"""] %% note"#,
            r#"Id(a) Open([) Label(\"x\") Literal(\"\") Close(]) Space( ) Comment(%% note)"#,
            Item,
            0,
        ),
        (
            r#"a["<b title="(%%)">Docs</b>"] %% note"#,
            r#"Id(a) Open([) Label(\"<b title=\"(%%)\">Docs</b>\") Close(]) Space( ) Comment(%% note)"#,
            Item,
            0,
        ),
        (
            "  ::icon()  a[x]",
            "Indent(  ) Keyword(::icon() Close()) Space(  ) Unexpected(a[x])",
            Directive,
            2,
        ),
        (
            "a{{x}  ",
            "Id(a) Open({{) Label(x) Close(}) MissingClose() Space(  )",
            Item,
            0,
        ),
        ("a[x)", "Id(a) Open([) Label(x) Close())", Item, 0),
        (
            "two words[Text]",
            "Id(two words) Open([) Label(Text) Close(])",
            Item,
            0,
        ),
        ("é[Café]", r"Id(é) Open([) Label(Café) Close(])", Item, 0),
        ("a]b [ ]", "Id(a]b ) Open([) Label( ) Close(])", Item, 0),
        ("a-)x(-", "Id(a-) Open()) Label(x) Close((-)", Item, 0),
        ("a[x-)", "Id(a) Open([) Label(x-) Close())", Item, 0),
        (
            "g[a (b)]",
            "Id(g) Open([) Label(a ) Close(() Unexpected(b)])",
            Item,
            0,
        ),
        (
            "a[\"[x]\"] %% note",
            r#"Id(a) Open([) Label(\"[x]\") Close(]) Space( ) Comment(%% note)"#,
            Item,
            0,
        ),
        (
            "a[x]%% note",
            "Id(a) Open([) Label(x) Close(]) Comment(%% note)",
            Item,
            0,
        ),
        (
            "a[x] tail",
            "Id(a) Open([) Label(x) Close(]) Space( ) Unexpected(tail)",
            Item,
            0,
        ),
        (
            "::ICON(fa)",
            "Keyword(::ICON() Value(fa) Close())",
            Directive,
            0,
        ),
        (
            ":::foo %% hi",
            "Keyword(:::) Value(foo %% hi)",
            Directive,
            0,
        ),
        ("plain %% note", "Label(plain %% note)", Item, 0),
        ("{", "Unknown({)", Item, 0),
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
        (
            "  []\n",
            r"Indent(  ) Open([) MissingLabel() Close(]) Eol(\n)",
            Item,
            2,
        ),
        (
            "  a(\n",
            r"Indent(  ) Id(a) Open(() MissingClose() Eol(\n)",
            Item,
            2,
        ),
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

fn map(body: &str) -> Document<Mermaid> {
    Document::new(
        Mermaid,
        &format!("mindmap\nroot\n  {body}")
            .encode_utf16()
            .collect::<Vec<_>>(),
    )
}

#[test]
fn mermaid_11_17_2_accepts_these_topics() {
    for topic in [
        r#"a["<b title="(ok)">Docs</b>"]"#,
        "a[\"<b title=\"abc\"\"]\n  Notes >",
        r#"a["x="]"#,
        r#"a["<b title="]"#,
        r#"a["<b title="]::icon()"#,
        r#"a["" ]"#,
        r#"a[""%% note]"#,
        "a(Rounded)",
        "c))Bang((",
        "d)Cloud(",
        "b{{Hex}}",
        "(-x-)",
        "-)x(-",
        "a[x(",
        "a[x[y]",
        "a[{]",
        "a[ \"x]",
        "a[\"\"x]",
        "a[x]::icon()",
        "a[x]:::",
        "::icon()text",
        "a[foo-))",
        "a[x]\r  b[y]",
        "a\r  %% b[]",
        "a[\"x\n  y\"]\r  b[z]",
        "a[\"x\"-)",
    ] {
        let d = map(topic);
        assert_eq!(d.line(2).unwrap().1.syntax.kind, Item, "{topic}");
        assert!(d.diagnostics().is_empty(), "{topic}");
    }
}

#[test]
fn only_the_opening_line_owns_the_statement() {
    for (start, end, kind) in [
        ("a[\"First", "last\"]", Item),
        ("a[\"`First", "last`\"]", Item),
        ("::icon(one", "two)", Directive),
        ("::icon(one", ")", Directive),
    ] {
        let open = map(start);
        assert_eq!(open.line(2).unwrap().1.syntax.kind, kind);
        assert_eq!(open.diagnostics().len(), 1);
        assert_eq!(open.diagnostics()[0].range, open.width()..open.width());
        let d = map(&format!("{start}\n%% \" ) `\"\n  [piece\n{end}\n    b"));
        for i in 3..=5 {
            assert_eq!(d.line(i).unwrap().1.syntax.kind, Trivia);
        }
        assert_eq!(d.line(6).unwrap().1.syntax.kind, Item);
        assert!(d.diagnostics().is_empty());
    }
}

#[test]
fn a_half_written_hexagon_closer_needs_one_more_brace() {
    let d = map("a{{x}");
    assert_eq!(d.diagnostics().len(), 1);
    assert_eq!(
        d.diagnostics()[0].kind,
        textify_mermaid::MermaidToken::MissingClose
    );
    assert_eq!(d.diagnostics()[0].range, d.width()..d.width());
}

#[test]
fn trailing_empty_icons_preserve_the_comment_range() {
    use textify_mermaid::MermaidToken::Comment;
    for prefix in ["a[Docs]::icon()", "::icon(fa)::icon()::ICON()"] {
        let d = map(&format!("{prefix} %% [status:: draft]"));
        let at = d.line(2).unwrap().0 + 2 + prefix.len() + 1;
        let comment = d.red().token_at(at).unwrap();
        assert_eq!(comment.green().kind(), textify_syntax::Kind::Token(Comment));
        assert_eq!(comment.range(), at..d.width());
        assert!(d.diagnostics().is_empty());
    }
}
