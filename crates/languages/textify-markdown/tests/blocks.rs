//! The tree of quotes, lists, tables, headings and what is in them. After every
//! edit, everything must equal a fresh parse.
use std::sync::LazyLock;
use textify_markdown::{Markdown, MarkdownToken, name};
use textify_syntax::{Document, Green, Kind};

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
type Range = std::ops::Range<usize>;
type Tree = Vec<(String, Range, usize)>;
fn tree(d: &Document<Markdown>, range: Range) -> Tree {
    let mut out = vec![];
    d.visit_tree(range, &mut |kind, range, depth| {
        let name = match kind {
            Kind::Document => "Document".into(),
            Kind::Branch => "Branch".into(),
            Kind::Node(k) => format!("{k:?}"),
            Kind::Token(k) => format!("'{k:?}"),
        };
        out.push((name, range, depth))
    })
    .unwrap();
    out
}
/// The tokens are the whole text, and a parent holds all its children.
fn check_shape(tree: &Tree, width: usize) {
    let mut at = 0;
    let mut open: Vec<Range> = vec![];
    for (name, range, depth) in tree {
        open.truncate(*depth);
        assert_eq!(open.len(), *depth, "{name} has no parent");
        if let Some(parent) = open.last() {
            assert!(parent.start <= range.start && range.end <= parent.end)
        }
        open.push(range.clone());
        if name.starts_with('\'') {
            assert_eq!(range.start, at);
            at = range.end
        }
    }
    assert_eq!(at, width)
}
/// Every element but the tokens, indented, with its text.
fn show(source: &str) -> String {
    let text = u(source);
    let mut out = String::new();
    for (name, range, depth) in tree(&Document::new(Markdown, &text), 0..text.len()) {
        if !name.starts_with('\'') && depth > 0 {
            let text = String::from_utf16(&text[range]).unwrap();
            out += &format!("{}{name} {text:?}\n", "  ".repeat(depth - 1));
        }
    }
    out
}

#[test]
fn one_line_opens_a_quote_a_list_and_an_item() {
    assert_eq!(
        show("> - item\n>   more\n> - next\n"),
        r#"Quote "> - item\n>   more\n> - next\n"
  List "- item\n>   more\n> - next\n"
    Item "- item\n>   more\n"
      Paragraph "item\n>   more\n"
    Item "- next\n"
      Paragraph "next\n"
"#
    );
}
#[test]
fn a_line_stays_in_a_quote_without_its_mark() {
    assert_eq!(
        show("> text\nmore\n\nafter\n"),
        "Quote \"> text\\nmore\\n\"\n  Paragraph \"text\\nmore\\n\"\nTrivia \"\\n\"\nParagraph \"after\\n\"\n"
    );
}
#[test]
fn a_fence_and_a_list_in_an_item() {
    assert_eq!(
        show("- a\n  ```js\n  b\n  ```\n  1. c\n\n     d\n"),
        r#"List "- a\n  ```js\n  b\n  ```\n  1. c\n\n     d\n"
  Item "- a\n  ```js\n  b\n  ```\n  1. c\n\n     d\n"
    Paragraph "a\n"
    Branch "```js\n  b\n  ```\n"
      Fence "```js\n"
      Code "b\n"
      Fence "```\n"
    OrderedList "1. c\n\n     d\n"
      Item "1. c\n\n     d\n"
        Paragraph "c\n"
        Trivia "\n"
        Paragraph "d\n"
"#
    );
}
#[test]
fn the_next_line_makes_a_heading_or_a_table() {
    assert_eq!(
        show("a\nTitle\n===\nb\n"),
        r#"Branch "a\nTitle\n===\nb\n"
  SetextHeading "a\nTitle\n===\n"
  Paragraph "b\n"
"#
    );
    assert_eq!(
        show("| a | **b** |\n| - | :-: |\n| 1 | 2 |\n\n| a |\n| - | - |\n"),
        r#"Table "| a | **b** |\n| - | :-: |\n| 1 | 2 |\n"
  TableHeader "| a | **b** |\n"
    Cell "a"
    Cell "**b**"
      Strong "**b**"
  TableRow "| 1 | 2 |\n"
    Cell "1"
    Cell "2"
Trivia "\n"
Paragraph "| a |\n| - | - |\n"
"#
    );
}
#[test]
fn inline_syntax_spans_lines() {
    assert_eq!(
        show("> x **bold\n> still [a `]`\n> link](to \"it\") y** z\n"),
        r#"Quote "> x **bold\n> still [a `]`\n> link](to \"it\") y** z\n"
  Paragraph "x **bold\n> still [a `]`\n> link](to \"it\") y** z\n"
    Strong "**bold\n> still [a `]`\n> link](to \"it\") y**"
      Link "[a `]`\n> link](to \"it\")"
        CodeSpan "`]`"
"#
    );
    // Without its end, or across two paragraphs, it is text.
    assert_eq!(show("**a\n\nb**\n").matches("Strong").count(), 0);
}

#[test]
fn a_paragraph_ends_after_definitions_and_before_a_table() {
    assert_eq!(
        show("[a]: b\n[c]:\n  d 'e'\ntext [x]\n| f |\n| - |\n| |\n"),
        r#"Definition "[a]: b\n"
Definition "[c]:\n  d 'e'\n"
Paragraph "text [x]\n"
  Link "[x]"
Table "| f |\n| - |\n| |\n"
  TableHeader "| f |\n"
    Cell "f"
  TableRow "| |\n"
    Cell ""
"#
    );
}
#[test]
fn any_text_in_brackets_is_a_link() {
    assert_eq!(
        show("- [ ] a [ ] [] [b [c] d] ![e] f[0] \\[g]\n- [x]\n"),
        r#"List "- [ ] a [ ] [] [b [c] d] ![e] f[0] \\[g]\n- [x]\n"
  Item "- [ ] a [ ] [] [b [c] d] ![e] f[0] \\[g]\n"
    Paragraph "[ ] a [ ] [] [b [c] d] ![e] f[0] \\[g]\n"
      Link "[c]"
      Image "![e]"
      Link "[0]"
  Item "- [x]\n"
    Paragraph "[x]\n"
      Link "[x]"
"#
    );
}

/// Markdown that recognizes `@due(` and `@schedule/"due date"(`.
static EXTENDED: LazyLock<Markdown> =
    LazyLock::new(|| Markdown::with_extensions(&[&["due"], &["schedule", "due date"]]));

/// What is in a paragraph of one line. The marks of links and names are shown as
/// their text.
fn line(source: &str) -> String {
    line_in(Markdown, source)
}
fn line_in(language: Markdown, source: &str) -> String {
    let text = u(source);
    let mut out = String::new();
    let mut open = 2;
    let tree = tree(&Document::new(language, &text), 0..text.len());
    check_shape(&tree, text.len());
    for (name, range, depth) in tree {
        if depth < 2 {
            continue;
        }
        out += &")".repeat(open - depth.min(open));
        if !out.is_empty() && depth <= open && !out.ends_with("(\0") {
            out.push(' ')
        }
        let text = String::from_utf16(&text[range]).unwrap();
        open = depth;
        out += &match name.strip_prefix('\'') {
            Some("LinkMark" | "NameMark") => text,
            Some(name) => format!("{name}:{text}"),
            None => {
                open += 1;
                format!("{name}(\0")
            }
        }
    }
    (out + &")".repeat(open - 2)).replace('\0', "")
}
/// Each is read as in Obsidian 1.15.1.
#[test]
fn wiki_links() {
    for (source, expected) in [
        ("[[a]]", "WikiLink([[ Target:a ]])"),
        ("![[a]]", "Embed(![[ Target:a ]])"),
        (
            "[[a#b|c]]",
            "WikiLink([[ Target:a # Fragment:b | Text:c ]])",
        ),
        ("![[a#b|c]]", "Embed(![[ Target:a # Fragment:b | Text:c ]])"),
        ("[[a#b#c]]", "WikiLink([[ Target:a # Fragment:b#c ]])"),
        ("[[a|b#c|d]]", "WikiLink([[ Target:a | Text:b#c|d ]])"),
        ("[[a\\|b]]", "WikiLink([[ Target:a \\| Text:b ]])"),
        // Without some of its parts.
        ("[[#a]]", "WikiLink([[ # Fragment:a ]])"),
        ("[[a#]]", "WikiLink([[ Target:a # ]])"),
        ("[[a|]]", "WikiLink([[ Target:a | ]])"),
        ("[[a#|b]]", "WikiLink([[ Target:a # | Text:b ]])"),
        ("[[|a]]", "WikiLink([[ | Text:a ]])"),
        ("[[#]]", "WikiLink([[ # ]])"),
        ("[[ ]]", "WikiLink([[ Target:  ]])"),
        ("[[]]", "Text:[[]]"),
        // It ends with the first `]]` after some text, and can hold brackets.
        ("[[a]b]]", "WikiLink([[ Target:a]b ]])"),
        ("[[a [b] c]]", "WikiLink([[ Target:a [b] c ]])"),
        ("[[a]]]", "WikiLink([[ Target:a ]]) Text:]"),
        ("[[]a]]", "WikiLink([[ Target:]a ]])"),
        ("[[]] a]]", "WikiLink([[ Target:]] a ]])"),
        ("[[[a]]]", "WikiLink([[ Target:[a ]]) Text:]"),
        ("[[[[a]]", "Text:[ WikiLink([[ Target:[a ]])"),
        (
            "[[a [[b]] c]]",
            "Text:[[a  WikiLink([[ Target:b ]]) Text: c]]",
        ),
        ("[[a](b) c]]", "WikiLink([[ Target:a](b) c ]])"),
        // Its parts are plain text.
        ("[[a|**b**]]", "WikiLink([[ Target:a | Text:**b** ]])"),
        ("[[a`b]]`", "WikiLink([[ Target:a`b ]]) Text:`"),
        (
            "[[a <!-- b]] -->",
            "WikiLink([[ Target:a <!-- b ]]) Text: -->",
        ),
        ("[[a&amp;b]]", "WikiLink([[ Target:a&amp;b ]])"),
        // What is around it.
        ("`[[a]]`", "CodeSpan(CodeMark:` Text:[[a]] CodeMark:`)"),
        ("a <!--[[b]]-->", "Text:a  Html:<!--[[b]]-->"),
        ("[a](b[[c]])", "Link([ Text:a ] ( Url:b[[c]] ))"),
        (
            "[a](b '[[c]]')",
            "Link([ Text:a ] ( Url:b Text:  Title:'[[c]]' ))",
        ),
        ("\\![[a]]", "Escape:\\! WikiLink([[ Target:a ]])"),
        (
            "_[[a_b]]_",
            "Emphasis(EmphasisMark:_ WikiLink([[ Target:a_b ]]) EmphasisMark:_)",
        ),
        (
            "[[a]][[b]]",
            "WikiLink([[ Target:a ]]) WikiLink([[ Target:b ]])",
        ),
        // It wins over an address, and a link can't hold it.
        ("[[a]](b)", "WikiLink([[ Target:a ]]) Text:(b)"),
        ("[[a]]: b", "WikiLink([[ Target:a ]]) Text:: b"),
        (
            "[a [[b]] c](d)",
            "Text:[a  WikiLink([[ Target:b ]]) Text: c](d)",
        ),
        (
            "[a ![[b]] c](d)",
            "Link([ Text:a  Embed(![[ Target:b ]]) Text: c ] ( Url:d ))",
        ),
    ] {
        assert_eq!(line(source), expected, "{source}")
    }
    assert!(!show("[[a\nb]]").contains("WikiLink"));
    let table = show("|a|\n|-|\n|[[b\\|c]]|\n|[[d|e]]|\n");
    assert!(table.contains(r#"WikiLink "[[b\\|c]]""#), "{table}");
    assert_eq!(table.matches("WikiLink").count(), 1);
}
/// Obsidian ends the emphasis in the first, and drops a bracket of the second.
#[test]
fn wiki_links_that_obsidian_breaks() {
    assert_eq!(
        line("*[[a*b]]*"),
        "Emphasis(EmphasisMark:* WikiLink([[ Target:a*b ]]) EmphasisMark:*)"
    );
    assert_eq!(
        line("[a][[b]]"),
        "Link([ Text:a ]) WikiLink([[ Target:b ]])"
    );
}
#[test]
fn a_link_with_an_address_wins_over_those_without_one() {
    for (source, expected) in [
        ("[a(b[, c])](d)", "Link([ Text:a(b[, c]) ] ( Url:d ))"),
        ("[[a] b](c)", "Link([ Text:[a] b ] ( Url:c ))"),
        (
            "[a [b][c] [d][]](e)",
            "Link([ Text:a [b][c] [d][] ] ( Url:e ))",
        ),
        (
            "[a [b [c] d] e](f)",
            "Link([ Text:a [b [c] d] e ] ( Url:f ))",
        ),
        // What else is in it stays, and emphasis can now go over the brackets.
        (
            "[*a [b* c]](d)",
            "Link([ Emphasis(EmphasisMark:* Text:a [b EmphasisMark:*) Text: c] ] ( Url:d ))",
        ),
        (
            "[<!--a--> `b` [c] <!--](d)",
            "Link([ Html:<!--a--> Text:  CodeSpan(CodeMark:` Text:b CodeMark:`) Text: [c] <!-- ] ( Url:d ))",
        ),
        (
            "[![a [b]](c)](d)",
            "Link([ Image(![ Text:a [b] ] ( Url:c )) ] ( Url:d ))",
        ),
        // An autolink can be in a link, as in cmark.
        (
            "[a [b] <cd:e>](f)",
            "Link([ Text:a [b]  Autolink(< Url:cd:e >) ] ( Url:f ))",
        ),
        // A label is still only a label, whatever is in it.
        (
            "[a [b][`c] d](e) `",
            "Link([ Text:a [b][`c] d ] ( Url:e )) Text: `",
        ),
        (
            "[a [b][```c] `d](e)",
            "Link([ Text:a [b][```c] `d ] ( Url:e ))",
        ),
        (
            "[a [b][<!--c] d](e) -->",
            "Link([ Text:a [b][<!--c] d ] ( Url:e )) Text: -->",
        ),
        (
            "[a [b][c](d) e](f)",
            "Link([ Text:a [b][c](d) e ] ( Url:f ))",
        ),
        // Two links with an address, or two without one, are as before.
        (
            "[a [b](c) d](e)",
            "Text:[a  Link([ Text:b ] ( Url:c )) Text: d](e)",
        ),
        ("[a [b] c]", "Text:[a  Link([ Text:b ]) Text: c]"),
        (
            "[a [b]][c]",
            "Text:[a  Link([ Text:b ]) Text:] Link([ Text:c ])",
        ),
        ("[a [b]] (c)", "Text:[a  Link([ Text:b ]) Text:] (c)"),
        (
            "![a [b]](c)",
            "Image(![ Text:a  Link([ Text:b ]) ] ( Url:c ))",
        ),
    ] {
        assert_eq!(line(source), expected, "{source}")
    }
}
/// The elements that a text's lines make, without what is in a paragraph. A
/// footnote is written with its label.
fn blocks(source: &str) -> String {
    let text = u(source);
    let mut out = String::new();
    let mut depths: Vec<usize> = vec![];
    for (name, range, depth) in tree(&Document::new(Markdown, &text), 0..text.len()) {
        let inline = ["Trivia", "Text", "Link", "FootnoteReference"];
        if depth == 0 || name.starts_with('\'') || inline.contains(&&*name) {
            continue;
        }
        while depths.last().is_some_and(|&d| d >= depth) {
            depths.pop();
            out.push(')')
        }
        out += if out.ends_with(')') { " " } else { "" };
        out += &name;
        if name == "Footnote" {
            let label = text[range].iter().skip_while(|&&c| c != 94).skip(1);
            let label: Vec<_> = label.copied().take_while(|&c| c != 93).collect();
            out += &format!(":{}", String::from_utf16(&label).unwrap())
        }
        out.push('(');
        depths.push(depth)
    }
    out + &")".repeat(depths.len())
}
#[test]
fn a_footnote_holds_blocks() {
    for (source, expected) in [
        // As GitHub, micromark 4.0.2 and Obsidian 1.15.1 read them.
        ("[^1]: a", "Footnote:1(Paragraph())"),
        ("[^1]:a", "Footnote:1(Paragraph())"),
        ("[^1]: a\n\n    b", "Footnote:1(Paragraph() Paragraph())"),
        ("[^1]: a\n\n\tb", "Footnote:1(Paragraph() Paragraph())"),
        ("[^1]: a\n\n\n    b", "Footnote:1(Paragraph() Paragraph())"),
        ("[^1]: a\n\n   b", "Footnote:1(Paragraph()) Paragraph()"),
        ("[^1]: a\nb", "Footnote:1(Paragraph())"),
        (
            "[^1]: a\n[^2]: b",
            "Footnote:1(Paragraph()) Footnote:2(Paragraph())",
        ),
        (
            "[^1]: a\n\n[^2]: b",
            "Footnote:1(Paragraph()) Footnote:2(Paragraph())",
        ),
        (
            "[^1]: a\n\n    - b\n    - c",
            "Footnote:1(Paragraph() List(Item(Paragraph()) Item(Paragraph())))",
        ),
        (
            "[^1]: - b\n    - c",
            "Footnote:1(List(Item(Paragraph()) Item(Paragraph())))",
        ),
        (
            "[^1]: a\n\n    > b",
            "Footnote:1(Paragraph() Quote(Paragraph()))",
        ),
        ("[^1]: a\n\n        b", "Footnote:1(Paragraph() Indented())"),
        ("[^1]:        a", "Footnote:1(Paragraph())"),
        ("[^1]: # a", "Footnote:1(Branch(Heading()))"),
        ("[^1]:", "Footnote:1()"),
        ("[^1]:\n\n    a", "Footnote:1(Paragraph())"),
        ("[^1]:\na", "Footnote:1() Paragraph()"),
        (
            "[^1]:\n    ```\n    b\n\n    c\n    ```\nd",
            "Footnote:1(Branch(Fence() Code() Code() Fence())) Paragraph()",
        ),
        ("[^1]: a\n# b", "Footnote:1(Paragraph()) Branch(Heading())"),
        (
            "- [^1]: a\n\n      b",
            "List(Item(Footnote:1(Paragraph() Paragraph())))",
        ),
        (
            "- a\n\n[^1]: b",
            "List(Item(Paragraph())) Footnote:1(Paragraph())",
        ),
        (
            "[^1]: a\n\n    [^2]: b",
            "Footnote:1(Paragraph() Footnote:2(Paragraph()))",
        ),
        ("[^1]: [^2]: b", "Footnote:1(Footnote:2(Paragraph()))"),
        ("   [^1]: a", "Footnote:1(Paragraph())"),
        ("    [^1]: a", "Indented()"),
        ("[^1]: https://a.b", "Footnote:1(Paragraph())"),
        ("[^*a*]: b", "Footnote:*a*(Paragraph())"),
        ("[^^]: b", "Footnote:^(Paragraph())"),
        // Obsidian reads the first as text and the second as a heading.
        ("a\n[^1]: b", "Paragraph() Footnote:1(Paragraph())"),
        ("[^1]: a\n---", "Footnote:1(Paragraph()) Rule()"),
        // GitHub ends the footnote before the blank line.
        ("[^1]: a\n  \n    b", "Footnote:1(Paragraph() Paragraph())"),
        (
            "> [^1]: a\n>\n>     b",
            "Quote(Footnote:1(Paragraph() Paragraph()))",
        ),
        // Without a label there is no footnote.
        ("[^]: a", "Definition()"),
        ("[^a b]: c", "Definition()"),
        ("[^a\nb]: c", "Definition()"),
        ("[^a[b]: c", "Paragraph()"),
        ("[^a\\]: c", "Paragraph()"),
        ("[^1] : a", "Paragraph()"),
        ("[^1", "Paragraph()"),
    ] {
        assert_eq!(blocks(source), expected, "{source:?}")
    }
    let parts: Vec<_> = tree(&Document::new(Markdown, &u(" [^ab]: \tc")), 0..10)
        .into_iter()
        .filter(|(name, ..)| name.starts_with('\''))
        .map(|(name, range, _)| (name, range))
        .collect();
    let expected = [
        ("'Indent", 0..1),
        ("'LinkMark", 1..3),
        ("'Label", 3..5),
        ("'LinkMark", 5..7),
        ("'Indent", 7..9),
        ("'Text", 9..10),
    ];
    assert_eq!(
        parts,
        expected.map(|(name, range)| (name.to_string(), range))
    );
}
#[test]
fn a_reference_is_not_a_link() {
    for (source, expected) in [
        ("[^1]", "FootnoteReference([^ Label:1 ])"),
        ("a[^b].", "Text:a FootnoteReference([^ Label:b ]) Text:."),
        (
            "[^1][^2]",
            "FootnoteReference([^ Label:1 ]) FootnoteReference([^ Label:2 ])",
        ),
        (
            "[^1][a]",
            "FootnoteReference([^ Label:1 ]) Link([ Text:a ])",
        ),
        (
            "[a][^1]",
            "Link([ Text:a ]) FootnoteReference([^ Label:1 ])",
        ),
        ("[^1][]", "FootnoteReference([^ Label:1 ]) Text:[]"),
        ("![^1]", "Text:! FootnoteReference([^ Label:1 ])"),
        ("[^*a*]", "FootnoteReference([^ Label:*a* ])"),
        (
            "*[^1]*",
            "Emphasis(EmphasisMark:* FootnoteReference([^ Label:1 ]) EmphasisMark:*)",
        ),
        ("`[^1]`", "CodeSpan(CodeMark:` Text:[^1] CodeMark:`)"),
        (
            "[a [^1] b](c)",
            "Link([ Text:a  FootnoteReference([^ Label:1 ]) Text: b ] ( Url:c ))",
        ),
        ("[a](b[^1])", "Link([ Text:a ] ( Url:b[^1] ))"),
        ("[[^1]]", "WikiLink([[ Target:^1 ]])"),
        ("[[^1]", "Text:[ FootnoteReference([^ Label:1 ])"),
        // An address makes it a link.
        ("[^1](a)", "Link([ Text:^1 ] ( Url:a ))"),
        ("![^1](a)", "Image(![ Text:^1 ] ( Url:a ))"),
        ("[^1](a b)", "FootnoteReference([^ Label:1 ]) Text:(a b)"),
        // Without a label it is one too.
        ("[^]", "Link([ Text:^ ])"),
        ("[^a b]", "Link([ Text:^a b ])"),
        ("[^a\\]b]", "Link([ Text:^a Escape:\\] Text:b ])"),
        ("[^a\\\\]", "Link([ Text:^a Escape:\\\\ ])"),
        ("\\[^1]", "Escape:\\[ Text:^1]"),
    ] {
        assert_eq!(line(source), expected, "{source}")
    }
    assert!(show("# a[^1]\n").contains(r#"FootnoteReference "[^1]""#));
    assert!(show("|a|\n|-|\n|b[^1]|\n").contains(r#"FootnoteReference "[^1]""#));
}
#[test]
fn a_task_starts_its_item() {
    let tasks = |s| {
        let text = u(s);
        let tree = tree(&Document::new(Markdown, &text), 0..text.len());
        tree.iter().filter(|e| e.0 == "'TaskMark").count()
    };
    assert_eq!(tasks("- [\t] a\n-\n  [x] b\n> -\n>   [ ] c\n"), 3);
    assert_eq!(tasks("- a\n\n  [x] b\n-\n[x] c\n- > [x] d\n[x] e\n"), 0);
}
#[test]
fn a_list_or_html_starts_as_the_specification_says() {
    assert!(show("p\n01. x\n").contains("OrderedList"));
    assert!(!show("p\n10. x\n").contains("OrderedList"));
    for html in ["</pre>\n*a*\n", "<style-a>\n*a*\n", "<?>\n", "<!-->\n"] {
        let shown = show(&format!("{html}\n# b\n"));
        assert!(shown.starts_with(&format!("HtmlBlock {html:?}")), "{shown}");
        assert!(shown.contains("Heading"), "{shown}");
    }
    assert!(show("<script/>\n*a*\n").contains("Emphasis"));
    // An address ends with its line, also after a backslash.
    assert_eq!(show("[ ](<a\\\nb>)\n").matches("Link").count(), 0);
    assert_eq!(show("[ ](<a\\>b>)\n").matches("Link").count(), 1);
}
#[test]
fn a_token_leaves_out_the_marks_of_later_lines() {
    let text = u("> [a](u 'b\n>  c') <d\n> e>\n");
    let tokens: Vec<_> = tree(&Document::new(Markdown, &text), 0..text.len())
        .into_iter()
        .filter(|e| ["'Title", "'Html", "'QuoteMark"].contains(&&*e.0))
        .map(|e| (e.0, String::from_utf16(&text[e.1]).unwrap()))
        .collect();
    let tokens: Vec<_> = tokens.iter().map(|(a, b)| (&a[1..], &**b)).collect();
    assert_eq!(
        tokens,
        [
            ("QuoteMark", ">"),
            ("Title", "'b\n"),
            ("QuoteMark", ">"),
            ("Title", "c'"),
            ("Html", "<d\n"),
            ("QuoteMark", ">"),
            ("Html", "e>")
        ]
    );
}
#[test]
fn long_marks_are_whole() {
    let line = |n, text: &str| format!("{}{text}", "`".repeat(n));
    for n in [128, 256, 65_535] {
        for name in ["", "mermaid"] {
            let code = format!(
                "{}{name}\n{}\n{}",
                line(n, ""),
                line(n - 1, ""),
                line(n, "")
            );
            for code in [code.replace('`', "~"), code] {
                assert_eq!(show(&code).matches("Fence ").count(), 2);
                assert_eq!(show(&code).matches("Code ").count(), 1);
            }
        }
    }
    let span = line(64, "a") + &line(64, "");
    assert_eq!(show(&span).matches("CodeSpan").count(), 1);
    let table = ["|a", "|-", "|b"]
        .map(|cell| cell.repeat(70_000))
        .join("\n");
    assert_eq!(show(&table).matches("TableRow").count(), 1);
    let uneven = "|a".repeat(255) + "\n" + &"|-".repeat(256);
    assert!(!show(&uneven).contains("Table"));
}
/// A diagram that its quote ends has its error before the next line's marks.
#[cfg(feature = "mermaid")]
#[test]
fn what_a_diagram_never_closes_is_before_the_next_block() {
    for (next, found) in [
        ("- [ ] a\n", "TaskMark"),
        ("a *b*\n", "Emphasis"),
        ("> *b*\n", "Emphasis"),
    ] {
        let text = u(&format!("> > ```mermaid\n> > mindmap\n> >   r[\"a\n{next}"));
        let tree = tree(&Document::new(Markdown, &text), 0..text.len());
        assert!(tree.iter().any(|e| e.0.ends_with(found)), "{next:?}");
        let missing: Vec<_> = tree.iter().filter(|e| e.1.is_empty()).collect();
        assert_eq!(missing.len(), 1, "{next:?}");
        assert_eq!(missing[0].0, "'Guest(MissingClose)");
    }
}

/// Checks that each text is read as the one below it.
fn reads(language: Markdown, cases: &[(&str, &str)]) {
    for (source, expected) in cases {
        assert_eq!(&line_in(language, source), expected, "{source}")
    }
}
#[test]
fn hashtags_and_mentions() {
    reads(
        Markdown,
        &[
            ("#work", "Hashtag(# Name:work)"),
            (
                "#work/design/mobile",
                "Hashtag(# Name:work / Name:design / Name:mobile)",
            ),
            (
                "Ask @org/design/mobile.",
                "Text:Ask  Mention(@ Name:org / Name:design / Name:mobile) Text:.",
            ),
            (
                "#journal/2027/01",
                "Hashtag(# Name:journal / Name:2027 / Name:01)",
            ),
            (
                "#Größe-2_x #标签 @नमस्ते",
                "Hashtag(# Name:Größe-2_x) Text:  Hashtag(# Name:标签) Text:  Mention(@ Name:नमस्ते)",
            ),
            // A letter of two units, before and inside.
            ("𠮷 #𠮷/a𠮷b", "Text:𠮷  Hashtag(# Name:𠮷 / Name:a𠮷b)"),
            // Only digits can be a hashtag. After `@` they are an amount.
            (
                "#123 #2027-01-08 #2027/01 #1.2",
                "Hashtag(# Name:123) Text:  Hashtag(# Name:2027-01-08) Text:  \
                 Hashtag(# Name:2027 / Name:01) Text:  Hashtag(# Name:1.2)",
            ),
            (
                "@2 @2.50 @1/2 @10-11 @2027/plan @\"123\"",
                "Text:@2 @2.50 @1/2  Mention(@ Name:10-11) Text:  \
                 Mention(@ Name:2027 / Name:plan) Text:  Mention(@ Name:\"123\")",
            ),
            // No part is empty.
            ("#. @ #/a @/ #\"\" #\" \"", "Text:#. @ #/a @/ #\"\" #\" \""),
            ("#work/", "Hashtag(# Name:work) Text:/"),
            ("@org//design", "Mention(@ Name:org) Text://design"),
            ("#a/\"\"/b", "Hashtag(# Name:a) Text:/\"\"/b"),
            // What ends a name.
            (
                "@alex's #a, #1,000 #b→ #c™",
                "Mention(@ Name:alex) Text:'s  Hashtag(# Name:a) Text:,  Hashtag(# Name:1) Text:,000  \
                 Hashtag(# Name:b) Text:→  Hashtag(# Name:c) Text:™",
            ),
            // So names can follow each other without a space.
            (
                "@john,@ana @john.doe,#v1.2",
                "Mention(@ Name:john) Text:, Mention(@ Name:ana) Text:  \
                 Mention(@ Name:john.doe) Text:, Hashtag(# Name:v1.2)",
            ),
            // A period does too, unless a letter or a digit comes right after it.
            (
                "@john.doe #v1.2 #a. @b... #c..d @e.🎉 #.f",
                "Mention(@ Name:john.doe) Text:  Hashtag(# Name:v1.2) Text:  \
                 Hashtag(# Name:a) Text:.  Mention(@ Name:b) Text:...  \
                 Hashtag(# Name:c) Text:..d  Mention(@ Name:e) Text:.🎉 #.f",
            ),
            ("#a- #-b @_c", "Hashtag(# Name:a) Text:- #-b @_c"),
            (
                "#a#b @c@d",
                "Hashtag(# Name:a) Text:#b  Mention(@ Name:c) Text:@d",
            ),
        ],
    )
}
#[test]
fn names_with_emoji() {
    for name in [
        "🎉",
        "party🎉",
        "🎉party",
        "a/🦊",
        "❤️",
        "👩‍👩‍👧",
        "👍🏽",
        "🇸🇬",
        "1️⃣",
        "🤷‍♀️x",
        "🎉-a",
    ] {
        let parts = name.replace('/', " / Name:");
        assert_eq!(
            line(&format!("#{name}")),
            format!("Hashtag(# Name:{parts})")
        );
        assert_eq!(
            line(&format!("@{name}.")),
            format!("Mention(@ Name:{parts}) Text:.")
        )
    }
    reads(
        Markdown,
        &[
            // The `#` of a keycap is part of the emoji.
            ("#️⃣ #⃣ a #️⃣b #️", "Text:#️⃣ #⃣ a #️⃣b #️"),
            ("#a#️⃣", "Hashtag(# Name:a) Text:#️⃣"),
            (
                "#️⃣#a 🎉#b ❤️@c",
                "Text:#️⃣ Hashtag(# Name:a) Text: 🎉 Hashtag(# Name:b) Text: ❤️ Mention(@ Name:c)",
            ),
            ("#\"a\"🎉", "Hashtag(# Name:\"a\") Text:🎉"),
            // A `_` beside an emoji can be a mark of emphasis.
            (
                "_#a_🎉",
                "Emphasis(EmphasisMark:_ Hashtag(# Name:a) EmphasisMark:_) Text:🎉",
            ),
            (
                "#🎉_a_ #a-_b_",
                "Hashtag(# Name:🎉) Emphasis(EmphasisMark:_ Text:a EmphasisMark:_) Text:  \
                 Hashtag(# Name:a) Text:- Emphasis(EmphasisMark:_ Text:b EmphasisMark:_)",
            ),
        ],
    )
}
#[test]
fn where_a_name_can_start() {
    for text in [
        "C# a@b.com url#frag a_@b.com x-#y é#a 𠮷@a",
        "docs/#a ##b @@c #@d &#e; x=#fff",
        "https://a.b/#c https://a.b/@c?d=(#e) x://y,@z",
        "a @\u{200b}b a\u{200d}@b",
        // The sign alone is in quotes, and the text after it isn't a name.
        "\"#\" and \"@\", or \"#\"和\"@\"",
        "“#” and “@”, or “#”和”, “#”和“@”",
    ] {
        assert_eq!(line(text), format!("Text:{text}"))
    }
    reads(
        Markdown,
        &[
            ("\\#a \\@b", "Escape:\\# Text:a  Escape:\\@ Text:b"),
            ("`#a`", "CodeSpan(CodeMark:` Text:#a CodeMark:`)"),
            ("a <!-- #a -->", "Text:a  Html:<!-- #a -->"),
            (
                "<a b=\"#c\"> <a@b.c>",
                "Html:<a b=\"#c\"> Text:  Autolink(< Url:a@b.c >)",
            ),
            (
                "[a](#b \"@c\")",
                "Link([ Text:a ] ( Url:#b Text:  Title:\"@c\" ))",
            ),
            (
                "[[a#b]] [[@c]]",
                "WikiLink([[ Target:a # Fragment:b ]]) Text:  WikiLink([[ Target:@c ]])",
            ),
            // Beside other marks, which stay what they are.
            (
                "(#a) \"@b\" —#c",
                "Text:( Hashtag(# Name:a) Text:) \" Mention(@ Name:b) Text:\" — Hashtag(# Name:c)",
            ),
            (
                "**#a** _@b_ _#c_d_ ~~#e~~",
                "Strong(EmphasisMark:** Hashtag(# Name:a) EmphasisMark:**) Text:  \
                 Emphasis(EmphasisMark:_ Mention(@ Name:b) EmphasisMark:_) Text:  \
                 Emphasis(EmphasisMark:_ Hashtag(# Name:c_d) EmphasisMark:_) Text:  \
                 Strikethrough(StrikeMark:~~ Hashtag(# Name:e) StrikeMark:~~)",
            ),
            (
                "@_a_",
                "Text:@ Emphasis(EmphasisMark:_ Text:a EmphasisMark:_)",
            ),
            (
                "#a/_b_",
                "Hashtag(# Name:a) Text:/ Emphasis(EmphasisMark:_ Text:b EmphasisMark:_)",
            ),
            (
                "[see #a](b) [@smith04, p. 7]",
                "Link([ Text:see  Hashtag(# Name:a) ] ( Url:b )) Text:  \
                 Link([ Mention(@ Name:smith04) Text:, p. 7 ])",
            ),
            ("https://a.b #c", "Text:https://a.b  Hashtag(# Name:c)"),
            (
                "https://a.b\u{3000}#c",
                "Text:https://a.b\u{3000} Hashtag(# Name:c)",
            ),
            // An address in the text of a link ends with the link.
            (
                "[https://a.b/#c](d),@e https://a.b,@f",
                "Link([ Text:https://a.b/#c ] ( Url:d )) Text:, Mention(@ Name:e) Text: https://a.b,@f",
            ),
            // But one in an address doesn't end it.
            (
                "http://[::1]#a [http://[b]#c](d)#e",
                "Text:http:// Link([ Text:::1 ]) Text:#a  \
                 Link([ Text:http://[b]#c ] ( Url:d )) Hashtag(# Name:e)",
            ),
            // Marks that nobody sees, which some programs put around a name.
            (
                "\u{2068}@a\u{2069} \u{feff}#b\u{ad} \u{61c}#c\u{61c}",
                "Text:\u{2068} Mention(@ Name:a) Text:\u{2069} \u{feff} Hashtag(# Name:b) \
                 Text:\u{ad} \u{61c} Hashtag(# Name:c) Text:\u{61c}",
            ),
        ],
    );
    assert_eq!(
        show("# Plan #work/ios.\n- [ ] #a\n> @b\n\n| #c | \n| - |\n| @d |\n\n    #e\n"),
        r##"Branch "# Plan #work/ios.\n- [ ] #a\n> @b\n\n| #c | \n| - |\n| @d |\n\n    #e\n"
  Heading "# Plan #work/ios.\n"
    Hashtag "#work/ios"
  List "- [ ] #a\n"
    Item "- [ ] #a\n"
      Paragraph "[ ] #a\n"
        Hashtag "#a"
  Quote "> @b\n"
    Paragraph "@b\n"
      Mention "@b"
  Trivia "\n"
  Table "| #c | \n| - |\n| @d |\n"
    TableHeader "| #c | \n"
      Cell "#c"
        Hashtag "#c"
    TableRow "| @d |\n"
      Cell "@d"
        Mention "@d"
  Trivia "\n"
  Indented "#e\n"
"##
    )
}
#[test]
fn names_in_quotes_or_with_backslashes() {
    reads(
        Markdown,
        &[
            (
                "#work/\"Product Design\".",
                "Hashtag(# Name:work / Name:\"Product Design\") Text:.",
            ),
            (
                "@org/Design\\ Team x",
                "Mention(@ Name:org / Name:Design\\ Team) Text: x",
            ),
            ("#\"AC/DC\"/b", "Hashtag(# Name:\"AC/DC\" / Name:b)"),
            ("#AC\\/DC", "Hashtag(# Name:AC\\/DC)"),
            ("@a\\,b", "Mention(@ Name:a\\,b)"),
            (
                "#\"The \\\"Good\\\" Parts\" x",
                "Hashtag(# Name:\"The \\\"Good\\\" Parts\") Text: x",
            ),
            // Smart quotes, also as a Mac puts them after `#`.
            (
                "#“a b” @“c d” #”e f” #\"g “h”\"",
                "Hashtag(# Name:“a b”) Text:  Mention(@ Name:“c d”) Text:  \
                 Hashtag(# Name:”e f”) Text:  Hashtag(# Name:\"g “h”\")",
            ),
            // A quote that isn't finished, or has more right after it.
            (
                "#\"a *b*",
                "Text:#\"a  Emphasis(EmphasisMark:* Text:b EmphasisMark:*)",
            ),
            ("#a/\"b c", "Hashtag(# Name:a) Text:/\"b c"),
            ("#a/\"b\"c", "Hashtag(# Name:a) Text:/\"b\"c"),
            ("#“a #“b”", "Text:#“a  Hashtag(# Name:“b”)"),
            // White space beside a quote is outside what is quoted.
            (
                "\"a #\", *b* \"#c/\" \"d\"",
                "Text:\"a #\",  Emphasis(EmphasisMark:* Text:b EmphasisMark:*) Text: \" \
                 Hashtag(# Name:c) Text:/\" \"d\"",
            ),
            ("#\"a \" @“\u{3000}b”", "Text:#\"a \" @“\u{3000}b”"),
            // After a quote, the next one ends what that quotes.
            (
                "“@”, *b* #”c d”",
                "Text:“@”,  Emphasis(EmphasisMark:* Text:b EmphasisMark:*) Text:  Hashtag(# Name:”c d”)",
            ),
            (
                "\"@a/\",\"@b/\"",
                "Text:\" Mention(@ Name:a) Text:/\",\" Mention(@ Name:b) Text:/\"",
            ),
            // A space needs a character on both sides.
            ("#a\\  b", "Hashtag(# Name:a) Text:\\  b"),
            ("#a\\", "Hashtag(# Name:a) Text:\\"),
            ("#\\ a", "Text:#\\ a"),
            ("#\\# @\\_a", "Text:# Escape:\\# Text: @ Escape:\\_ Text:a"),
            ("#a\\ (b)", "Hashtag(# Name:a) Text:\\ (b)"),
        ],
    );
    // A backslash at the end of a line is still a line break, and no quote goes on.
    let breaks = tree(&Document::new(Markdown, &u("#a\\\n@\"b\nc\"\n")), 0..11);
    assert_eq!(breaks[2], ("Hashtag".into(), 0..2, 2));
    assert_eq!(breaks[5], ("'HardBreak".into(), 2..3, 2));
    assert!(breaks.iter().all(|e| e.0 != "Mention"));

    for (written, said) in [
        ("a-b_c", "a-b_c"),
        ("\"Product Design\"", "Product Design"),
        ("Product\\ Design", "Product Design"),
        ("“Product Design”", "Product Design"),
        ("”Product Design”", "Product Design"),
        ("\"The \\\"Good\\\" Parts\"", "The \"Good\" Parts"),
        ("The\\ \\\"Good\\\"\\ Parts", "The \"Good\" Parts"),
        ("AC\\/DC", "AC/DC"),
        ("\"a\\\\b\\c (d)\"", "a\\b\\c (d)"),
        ("a\\(𠮷\\)", "a(𠮷)"),
    ] {
        assert_eq!(name(&u(written)), u(said), "{written}")
    }
}
#[test]
fn hashtags_with_a_value() {
    reads(
        Markdown,
        &[
            ("#mood(8).", "Hashtag(# Name:mood ( Value:8 )) Text:."),
            (
                "#health/\"body weight\"(72.5)",
                "Hashtag(# Name:health / Name:\"body weight\" ( Value:72.5 ))",
            ),
            (
                "#\"rate (hourly)\"(50) #a\\(b\\)(c)",
                "Hashtag(# Name:\"rate (hourly)\" ( Value:50 )) Text:  \
                 Hashtag(# Name:a\\(b\\) ( Value:c ))",
            ),
            // It is as it is written, up to the `)` that fits.
            (
                "#a( *b* (c) \\) )*",
                "Hashtag(# Name:a ( Value: *b* (c) \\)  )) Text:*",
            ),
            // As in code, that counts before a link or emphasis does.
            (
                "([#a(b](c) *d*)",
                "Text:([ Hashtag(# Name:a ( Value:b](c) *d* ))",
            ),
            ("#a()", "Hashtag(# Name:a ( ))"),
            ("#a (b)", "Hashtag(# Name:a) Text: (b)"),
            // Without that, it is ordinary text.
            (
                "#a(*b* (c)",
                "Hashtag(# Name:a) Text:( Emphasis(EmphasisMark:* Text:b EmphasisMark:*) Text: (c)",
            ),
            (
                "#a(#b(c)",
                "Hashtag(# Name:a) Text:( Hashtag(# Name:b ( Value:c ))",
            ),
            (
                "#123(a) @1(b)",
                "Hashtag(# Name:123 ( Value:a )) Text: @1(b)",
            ),
        ],
    );
    assert!(!show("#a(b\nc)\n").contains("Value") && show("#a(b\nc)\n").contains("\"#a\""));
}
#[test]
fn a_mention_is_an_extension_only_with_a_known_name() {
    let link = "Mention(@ Name:due) Text:( Link([ Text:a ] ( Url:b )) Text:)";
    reads(Markdown, &[("@due([a](b))", link)]);
    reads(
        *EXTENDED,
        &[
            ("@due([a](b))", "Extension(@ Name:due ( Value:[a](b) ))"),
            (
                "@schedule/\"due date\"(2027-01-08 09:00)",
                "Extension(@ Name:schedule / Name:\"due date\" ( Value:2027-01-08 09:00 ))",
            ),
            (
                "@schedule/due\\ date(x)",
                "Extension(@ Name:schedule / Name:due\\ date ( Value:x ))",
            ),
            // The whole name has to be known, in these letters.
            (
                "@\"schedule/due date\"(x)",
                "Mention(@ Name:\"schedule/due date\") Text:(x)",
            ),
            (
                "@a/due(x) @Due(x)",
                "Mention(@ Name:a / Name:due) Text:(x)  Mention(@ Name:Due) Text:(x)",
            ),
            (
                "@alex(**lead**)",
                "Mention(@ Name:alex) Text:( Strong(EmphasisMark:** Text:lead EmphasisMark:**) Text:)",
            ),
            (
                "@due @due (x)",
                "Mention(@ Name:due) Text:  Mention(@ Name:due) Text: (x)",
            ),
            ("#due(x)", "Hashtag(# Name:due ( Value:x ))"),
            // Known, with a value that is empty or not finished.
            ("@due()", "Extension(@ Name:due ( ))"),
            (
                "@due(a *b*",
                "Extension(@ Name:due () Text:a  Emphasis(EmphasisMark:* Text:b EmphasisMark:*)",
            ),
        ],
    );
}

fn same_tree(a: &Green<Markdown>, b: &Green<Markdown>) {
    assert_eq!((a.kind(), a.width()), (b.kind(), b.width()));
    assert_eq!(a.child_count(), b.child_count());
    for i in 0..a.child_count() {
        let ((p, x), (q, y)) = (a.child(i).unwrap(), b.child(i).unwrap());
        assert_eq!(p, q);
        same_tree(&x, &y)
    }
}
fn verify(d: &Document<Markdown>, source: &[u16]) -> Tree {
    let fresh = Document::new(*EXTENDED, source);
    assert_eq!(d.line_count(), fresh.line_count());
    for i in 0..d.line_count() {
        let ((p, x), (q, y)) = (d.line(i).unwrap(), fresh.line(i).unwrap());
        assert_eq!((p, &x.source[..]), (q, &y.source[..]));
        assert_eq!((&x.tokens, x.syntax), (&y.tokens, y.syntax));
        assert_eq!((x.before(), x.after()), (y.before(), y.after()));
    }
    same_tree(d.green(), fresh.green());
    let whole = tree(d, 0..source.len());
    check_shape(&whole, source.len());
    assert_eq!(whole, tree(&fresh, 0..source.len()));
    // The marks of quotes and items are never part of another token.
    let mark = |k: &MarkdownToken| matches!(k, MarkdownToken::QuoteMark | MarkdownToken::ListMark);
    let mut marks = vec![];
    for i in 0..fresh.line_count() {
        let (mut at, line) = fresh.line(i).unwrap();
        for t in line.tokens.iter() {
            if mark(&t.kind) {
                marks.push((format!("'{:?}", t.kind), at..at + t.width))
            }
            at += t.width
        }
    }
    let found = whole
        .iter()
        .filter(|e| ["'QuoteMark", "'ListMark"].contains(&&*e.0));
    assert!(
        found
            .map(|e| (&e.0, &e.1))
            .eq(marks.iter().map(|e| (&e.0, &e.1)))
    );
    // Only the end of the text can have an error that no line holds.
    for error in d.diagnostics() {
        let name = format!("'{:?}", error.kind);
        let found = |e: &(String, Range, usize)| e.0 == name && e.1 == error.range;
        assert!(error.range.start == source.len() || whole.iter().any(found))
    }
    whole
}

const SOURCES: &[&str] = &[
    "> - item\n>   more\n> - next\n>\n> text\nlazy\n\n- a\n\n  - b\n    ```\n    c\n    ```\n  - d\n- e\n",
    "Title\n===\n\na\nb\n---\n| a | b |\n| - | - |\n| 1 | **2** |\nx\n\n1. a\n2. b\n   > c\n   d\n",
    "a **b\nc** [d](e\n) `f\ng` *h _i*_\n> # j\n> k\n> ===\n\n-\n\n  l\n-\n  m\n",
    "# A\n- ## B\n  c\n\n  ## D\n- e\n\n```mermaid\nmindmap\n  r\n    s\n```\n> ```mermaid\n> mindmap\n>   r[a\n>     s\n> ```\n\n    f\n",
    "> ```mermaid\n> mindmap\n>   r[\"a\n- [ ] b\n\n- ```mermaid\n  gantt\n  accDescr { a\nc\n",
    "> ~~~ mermaid a\n> mindmap\n>   r\n> ```\n>     s[\"t\n> ~~~~\n\n- ````mermaid\n  gantt\n  ```\n  T :1d\n  ````\n  b\n",
    "[a]: <b c> 'd\n e'\n[f]:\n/g\n> [a] ![b][a] [c][]\n> x\n> | a \\| b |\n> | - |\n> c\n\n<div>\n*a*\n\n<!-- b\n\nc --> d\ne <b\nc=d> &amp;\n",
    "> [[a#b|c]] *![[d]]*\n> [e\n> [f] `g` [h][i]](j)\n\n| [[k\\|l]] | [m [n]](o) |\n| - | - |\n| [[p|q]] |\n",
    "- [ ] a ~~b~~  \n  c\\\n  d\n- [x] <https://a.b> <a@b.c>\n\n\t- e\n\n\t\tf\n\n### g ##\n<pre>\n\n</pre>\n~~~ js\n\t h\n~~~\n",
    "a[^1]\n[^1]: b[^2][^3](c)\n\n    - d\n\n    [^2]: e\n    f\n[^3]:\n\n\t```\n\tg\n\t```\n    # h\n\n    i\n> - [^4]: j\n>\n>       k\n",
    "# 𠮷 #a/\"b c\"/d(1) #\n@due(2 (3)) @schedule/due\\ date(4\n> *#e\\ f* [@g](h) `#i\n> @j` #“k l”(m)\n\n| @due(n\\|o) | #p |\n| - | - |\n| @q(**r**) |\n",
];
const PIECES: &[&str] = &[
    "#a",
    "@due(",
    "/",
    "\"",
    "“",
    "”",
    "\\ ",
    "(",
    "𠮷",
    "🎉",
    "❤️",
    ".",
    "://",
    "[^",
    "]:",
    "[^1]: ",
    "[[",
    "]]",
    "![[",
    "#",
    "\\|",
    ">",
    "> ",
    "- ",
    "  ",
    "    ",
    "\n",
    "\n\n",
    "1. ",
    "* ",
    "# ",
    "===\n",
    "---\n",
    "|",
    "| - | - |\n",
    "**",
    "*",
    "_",
    "`",
    "```\n",
    "```mermaid\n",
    "~~~ mermaid a\n",
    "~~~",
    "[",
    "](",
    ")",
    "\\",
    "x",
    " ",
    "\r\n",
    "\t",
    "[a]: b\n",
    "]:",
    "<",
    ">",
    "<!--",
    "-->",
    "<pre>",
    "</pre>",
    "<b>",
    "\n\t",
    "~~",
    "[ ] ",
    "&amp;",
    "  \n",
];
struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}
#[test]
fn streams_of_edits() {
    std::thread::scope(|scope| {
        for (n, source) in SOURCES.iter().enumerate() {
            scope.spawn(move || {
                let mut random = Random(0x9e37_79b9_7f4a_7c15 + n as u64);
                for _ in 0..200 {
                    let mut text = u(source);
                    let mut d = Document::new(*EXTENDED, &text);
                    let mut old = verify(&d, &text);
                    for _ in 0..120 {
                        let from = random.below(text.len() + 1);
                        let width = if random.below(3) == 0 {
                            random.below(8)
                        } else {
                            0
                        };
                        let to = (from + width).min(text.len());
                        let insert = match random.below(4) {
                            0 => vec![],
                            1 => {
                                let start = random.below(text.len() + 1);
                                text[start..(start + random.below(16)).min(text.len())].to_vec()
                            }
                            _ => u(PIECES[random.below(PIECES.len())]),
                        };
                        let kept = d.clone_text();
                        d = d.edit(from..to, &insert).unwrap();
                        assert_eq!(kept, text);
                        let (cut, added) = (to - from, insert.len());
                        text.splice(from..to, insert);
                        let new = verify(&d, &text);
                        // What doesn't touch the change is as before, only moved.
                        let changed = d.changed.clone();
                        let end = changed.end + cut - added;
                        let mut kept: Vec<_> = old
                            .iter()
                            .filter(|e| e.1.end < changed.start || e.1.start > end)
                            .map(|e| (e.0.clone(), e.1.clone()))
                            .collect();
                        for (_, r) in kept.iter_mut().filter(|e| e.1.start > end) {
                            *r = r.start + added - cut..r.end + added - cut
                        }
                        let found: Vec<_> = new
                            .iter()
                            .filter(|e| e.1.end < changed.start || e.1.start > changed.end)
                            .map(|e| (e.0.clone(), e.1.clone()))
                            .collect();
                        assert_eq!(found, kept);
                        // A range gives the same elements as the whole text does.
                        let a = random.below(text.len() + 1);
                        let b = (a + random.below(20)).min(text.len());
                        let mut whole = new.clone();
                        whole.retain(|(_, r, _)| r.start <= b && a <= r.end);
                        assert_eq!(tree(&d, a..b), whole);
                        old = new
                    }
                }
            });
        }
    })
}
trait Text {
    fn clone_text(&self) -> Vec<u16>;
}
impl Text for Document<Markdown> {
    fn clone_text(&self) -> Vec<u16> {
        let mut out = vec![];
        self.visit_text(0..self.width(), &mut |s| out.extend_from_slice(s));
        out
    }
}
