use textify_syntax::{Document, Green, Kind};
use textify_yaml::{Yaml, YamlToken};

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn doc(s: &str) -> Document<Yaml> {
    Document::new(Yaml, &u(s))
}
fn text(g: &Green<Yaml>) -> String {
    String::from_utf16_lossy(g.text().unwrap())
}
/// One row per line: two spaces for each branch it is inside, then its kind and its text.
fn outline(s: &str) -> String {
    fn walk(g: &Green<Yaml>, depth: usize, out: &mut String) {
        if let Kind::Node(kind) = g.kind() {
            let row = format!("{}{kind:?} {}", "  ".repeat(depth), text(g).trim());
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
/// The tokens of the first line, without its line ending.
fn tokens(s: &str) -> String {
    let d = doc(s);
    let line = d.line(0).unwrap().1;
    let mut at = 0;
    let mut out = vec![];
    for t in line.tokens.iter() {
        let piece = String::from_utf16_lossy(&line.source[at..at + t.width]);
        at += t.width;
        if t.kind != YamlToken::Eol {
            out.push(format!("{:?}({piece})", t.kind))
        }
    }
    out.join(" ")
}
#[test]
fn entries_nest_by_indentation() {
    let source = "a: 1\nb:\n  c: x\n  d:\n  - 1\n  - 2\n  e:\n    - 3\nf: 4\n";
    let expected = "\
Entry a: 1
Entry b:
  Entry c: x
  Entry d:
    Item - 1
    Item - 2
  Entry e:
    Item - 3
Entry f: 4
";
    assert_eq!(outline(source), expected)
}
#[test]
fn a_dash_line_holds_the_rest_of_its_mapping() {
    let source = "- name: a\n  items:\n    - 1\n  other: 2\n- - x\n  - y\n-\n  alone: 1\n";
    let expected = "\
Item - name: a
  Entry items:
    Item - 1
  Entry other: 2
Item - - x
  Item - y
Item -
  Entry alone: 1
";
    assert_eq!(outline(source), expected)
}
#[test]
fn a_marker_opens_its_document() {
    let source = "a: 1\n---\nb: 2\n--- # two\n- c\n...\n";
    let expected = "\
Entry a: 1
Marker ---
  Entry b: 2
Marker --- # two
  Item - c
Marker ...
";
    assert_eq!(outline(source), expected);
    // Lines after `...` are under it, since only a marker starts a document.
    assert_eq!(
        outline("a: 1\n...\nb: 2\n"),
        "Entry a: 1\nMarker ...\n  Entry b: 2\n"
    );
    // Dashes that aren't alone at the start of a line are text.
    assert_eq!(
        outline(" ---\n----\n---x\n"),
        "Value ---\nValue ----\nValue ---x\n"
    )
}
#[test]
fn blank_lines_and_comments_stay_where_they_are() {
    let source = "a:\n  b: 1\n\n  # note\n  c: 2\n# end\nd: 3\n";
    let expected = "\
Entry a:
  Entry b: 1
    Trivia
    Trivia # note
  Entry c: 2
    Trivia # end
Entry d: 3
";
    assert_eq!(outline(source), expected)
}
#[test]
fn a_block_scalar_takes_the_lines_indented_past_its_key() {
    let source = "a:\n  key: |\n    text\n\n     # not a comment\n    k: v\n  next: 1\n";
    let expected = "\
Entry a:
  Entry key: |
    Text text
    Trivia
    Text # not a comment
    Text k: v
  Entry next: 1
";
    assert_eq!(outline(source), expected);
    // The text is indented past the key, not past the dash.
    let source = "- key: >-\n   text\n  next: 1\n- |\n text\n";
    let expected = "\
Item - key: >-
  Text text
  Entry next: 1
Item - |
  Text text
";
    assert_eq!(outline(source), expected);
    // At the top of a document only a marker ends it.
    let source = "--- |\ntext\nk: v\n---\nk: v\n";
    assert_eq!(
        outline(source),
        "Marker --- |\n  Text text\n  Text k: v\nMarker ---\n  Entry k: v\n"
    );
    // A byte order mark or an anchor before the key doesn't move the key.
    for source in [
        "\u{feff}key: |\n text\nnext: 1\n",
        "&a key: |\n text\nnext: 1\n",
        "\u{feff}- |\n text\nnext: 1\n",
    ] {
        let rows = outline(source);
        assert_eq!(
            rows.lines().skip(1).collect::<Vec<_>>(),
            ["  Text text", "Entry next: 1"]
        );
    }
    for header in ["|", ">", "|-", ">+", "|2", "|2-", ">-9"] {
        assert_eq!(
            tokens(&format!("k: {header}")),
            format!("Key(k) Colon(:) Space( ) Block({header})")
        );
    }
    for header in ["|x", "|--", "|22", ">0", "|a b"] {
        assert!(
            tokens(&format!("k: {header}")).contains("Unquoted("),
            "{header}"
        );
        assert_eq!(
            outline(&format!("k: {header}\n  t: 1\n")).lines().nth(1),
            Some("  Entry t: 1")
        );
    }
}
#[test]
fn a_flow_collection_continues_until_it_closes() {
    let source = "key: [a,\n  b, {c: 1,\n# note\n  d: 2}\n]\nnext: 1\n";
    let expected = "\
Entry key: [a,
  Value b, {c: 1,
  Trivia # note
  Value d: 2}
  Value ]
Entry next: 1
";
    assert_eq!(outline(source), expected);
    let d = doc(source);
    let piece = |i: usize| {
        let line = d.line(i).unwrap().1;
        let kinds: Vec<_> = line
            .tokens
            .iter()
            .map(|t| format!("{:?}", t.kind))
            .collect();
        kinds.join(" ")
    };
    assert_eq!(
        piece(1),
        "Indent Scalar Comma Space Open Scalar Colon Space Scalar Comma Eol"
    );
    assert_eq!(piece(3), "Indent Scalar Colon Space Scalar Close Eol");
    assert_eq!(piece(4), "Close Eol");
    // Once it closes, the lines after it are read as before.
    assert_eq!(
        outline("[a,\nb]\nk: v\n"),
        "Value [a,\nValue b]\nEntry k: v\n"
    );
    // One that is never closed ends where the indentation says it must.
    let source = "a:\n  key: [a,\n    b\n  next: 1\nlast: {\n";
    let expected = "\
Entry a:
  Entry key: [a,
    Value b
  Entry next: 1
Entry last: {
";
    assert_eq!(outline(source), expected)
}
#[test]
fn text_outside_the_subset_keeps_its_place() {
    // Anchors and tags are skipped, and the node after them is still read.
    let source =
        "base: &b\n  x: 1\n&k key: !!str v\n- *b\n? complex\n\tx: 1\nq: \"open\n  r: 's\nt: 1\n";
    let expected = "\
Entry base: &b
  Entry x: 1
Entry &k key: !!str v
  Item - *b
    Unknown ? complex
    Unknown x: 1
Entry q: \"open
  Value r: 's
Entry t: 1
";
    assert_eq!(outline(source), expected);
    for (line, expected) in [
        (
            "x: &a !!str v",
            "Key(x) Colon(:) Space( ) Unknown(&a) Space( ) Unknown(!!str) Space( ) Scalar(v)",
        ),
        (
            "&k key: v",
            "Unknown(&k) Space( ) Key(key) Colon(:) Space( ) Scalar(v)",
        ),
        (
            "k: *alias # c",
            "Key(k) Colon(:) Space( ) Unknown(*alias) Space( ) Comment(# c)",
        ),
        (
            "k: \"open # c",
            "Key(k) Colon(:) Space( ) Quoted(\"open # c)",
        ),
        (
            "k: 'a' b",
            "Key(k) Colon(:) Space( ) Quoted('a') Space( ) Unexpected(b)",
        ),
        ("a: b: c", "Key(a) Colon(:) Space( ) Unquoted(b: c)"),
        ("a: b:", "Key(a) Colon(:) Space( ) Unquoted(b:)"),
        ("k: - x", "Key(k) Colon(:) Space( ) Unquoted(- x)"),
        ("k: ]", "Key(k) Colon(:) Space( ) Unquoted(])"),
        (
            "k: [a] b",
            "Key(k) Colon(:) Space( ) Open([) Scalar(a) Close(]) Space( ) Unexpected(b)",
        ),
        (": v", "Unknown(: v)"),
        ("? a: b", "Unknown(? a: b)"),
        ("\"a\":b", "Quoted(\"a\") Unexpected(:b)"),
        (
            "k: \"a\"#c",
            "Key(k) Colon(:) Space( ) Quoted(\"a\") Unknown(#c)",
        ),
        (
            "k: [a]#c",
            "Key(k) Colon(:) Space( ) Open([) Scalar(a) Close(]) Unknown(#c)",
        ),
        ("%YAML 1.2", "Unknown(%YAML 1.2)"),
    ] {
        assert_eq!(tokens(line), expected, "{line}")
    }
}
#[test]
fn a_line_is_split_into_its_parts() {
    for (line, expected) in [
        (
            "  key: value # note",
            "Indent(  ) Key(key) Colon(:) Space( ) Scalar(value) Space( ) Comment(# note)",
        ),
        ("key:", "Key(key) Colon(:)"),
        ("key : v", "Key(key) Space( ) Colon(:) Space( ) Scalar(v)"),
        (
            "a b: c d  ",
            "Key(a b) Colon(:) Space( ) Scalar(c d) Space(  )",
        ),
        (
            "- \"a b\": 'c''d'",
            "Dash(-) Space( ) Key(\"a b\") Colon(:) Space( ) Quoted('c''d')",
        ),
        (
            "\"a\\\"b\" : 1",
            "Key(\"a\\\"b\") Space( ) Colon(:) Space( ) Scalar(1)",
        ),
        ("-", "Dash(-)"),
        ("-  - x", "Dash(-) Space(  ) Dash(-) Space( ) Scalar(x)"),
        ("-x", "Scalar(-x)"),
        (
            "url: http://a:80/b#c",
            "Key(url) Colon(:) Space( ) Scalar(http://a:80/b#c)",
        ),
        ("a:b", "Scalar(a:b)"),
        (
            "k:\tv\t# c",
            "Key(k) Colon(:) Space(\t) Scalar(v) Space(\t) Comment(# c)",
        ),
        ("k: # c", "Key(k) Colon(:) Space( ) Comment(# c)"),
        ("#c: 1", "Comment(#c: 1)"),
        ("a #b: 1", "Scalar(a) Space( ) Comment(#b: 1)"),
        (
            "k: \"a # b\" # c",
            "Key(k) Colon(:) Space( ) Quoted(\"a # b\") Space( ) Comment(# c)",
        ),
        (
            "k: {a: [1, \"x\"], 'b':2,c: } # c",
            "Key(k) Colon(:) Space( ) Open({) Scalar(a) Colon(:) Space( ) Open([) Scalar(1) Comma(,) \
             Space( ) Quoted(\"x\") Close(]) Comma(,) Space( ) Quoted('b') Colon(:) Scalar(2) Comma(,) \
             Scalar(c) Colon(:) Space( ) Close(}) Space( ) Comment(# c)",
        ),
        (
            "[a b, c:d, &x e]",
            "Open([) Scalar(a b) Comma(,) Space( ) Scalar(c:d) Comma(,) Space( ) Unknown(&x) Space( ) Scalar(e) Close(])",
        ),
        ("   \t", "Indent(   ) Space(\t)"),
    ] {
        assert_eq!(tokens(line), expected, "{line}")
    }
}
#[test]
fn a_value_may_follow_on_the_next_line() {
    let source = "key:\n  value here\nlong: first\n  second\nflow:\n  [1, 2]\n";
    let expected = "\
Entry key:
  Value value here
Entry long: first
  Value second
Entry flow:
  Value [1, 2]
";
    assert_eq!(outline(source), expected)
}
#[test]
fn the_source_is_kept_exactly() {
    let mut source = u("\u{feff}a: 1\r\nb: |\r\n  x\r\n\r\nc: \"\u{1f9ea}\"\rd");
    source.extend([0xd800, 10, 0xdc00, 58, 32, 0xd800]);
    let d = Document::new(Yaml, &source);
    let kept: Vec<u16> = (0..d.line_count())
        .flat_map(|i| d.line(i).unwrap().1.source.to_vec())
        .collect();
    assert_eq!(kept, source);
    assert_eq!(
        tokens("\u{feff}a: 1\r\n"),
        "Unknown(\u{feff}) Key(a) Colon(:) Space( ) Scalar(1) Eol(\r\n)".replace(" Eol(\r\n)", "")
    );
    assert_eq!(
        outline("a:\r\n  b: |\r\n    x\r\n  c: 1\r\n"),
        "Entry a:\n  Entry b: |\n    Text x\n  Entry c: 1\n"
    )
}
#[test]
fn the_level_of_a_line_is_its_indentation() {
    let d = doc("a:\n  b: |\n    text\n\n      more\n  - c\n# d\n");
    let levels: Vec<_> = (0..d.line_count())
        .map(|i| d.line(i).unwrap().1.syntax.level)
        .collect();
    assert_eq!(levels, [0, 2, 4, 0, 6, 2, 0]);
}
#[test]
fn an_indentation_or_a_depth_past_255_counts_as_255() {
    let kinds = |source: &str| {
        let d = doc(source);
        (0..d.line_count())
            .map(|i| d.line(i).unwrap().1.syntax.kind)
            .collect::<Vec<_>>()
    };
    use textify_yaml::YamlSyntax::{Entry, Text, Value};
    let (deep, mid) = (" ".repeat(300), " ".repeat(100));
    // The block scalar still ends at a line that is clearly outside it, but
    // no longer at a key of its own indentation.
    let source = format!("{deep}k: |\n{deep}  text\n{deep}k: 1\n{mid}k: 1\n");
    assert_eq!(kinds(&source), [Entry, Text, Text, Entry]);
    let near = " ".repeat(250);
    let source = format!("{near}k: |\n{near}  text\n{near}k: 1\n");
    assert_eq!(kinds(&source), [Entry, Text, Entry]);
    // A flow collection that opens 256 brackets is still open on the next line.
    let source = format!("k: {}\n  x: 1\n", "[".repeat(256));
    assert_eq!(kinds(&source), [Entry, Value]);
}
/// Each error with its text. One without a width has the line it is on, before `|`.
fn errors(s: &str) -> Vec<String> {
    let units = u(s);
    let d = Document::new(Yaml, &units);
    let show = |units: &[u16]| String::from_utf16_lossy(units);
    d.diagnostics()
        .into_iter()
        .map(|e| {
            if !e.range.is_empty() {
                return format!("{:?} {}", e.kind, show(&units[e.range]));
            }
            let at = e.range.start;
            let from = units[..at]
                .iter()
                .rposition(|&c| c == 10)
                .map_or(0, |i| i + 1);
            let to = units[at..].iter().position(|&c| c == 10);
            let to = to.map_or(units.len(), |i| at + i);
            format!(
                "{:?} {}|{}",
                e.kind,
                show(&units[from..at]),
                show(&units[at..to])
            )
        })
        .collect()
}
#[test]
fn a_mistake_has_a_kind_and_a_range() {
    for (source, expected) in [
        ("a: b: c # d\n", "Unquoted b: c"),
        ("a: b:\n", "Unquoted b:"),
        ("- a: b: c\n", "Unquoted b: c"),
        ("a: @b\n", "Unquoted @b"),
        ("a: `b`\n", "Unquoted `b`"),
        ("a: %b\n", "Unquoted %b"),
        ("a: - b\n", "Unquoted - b"),
        ("a: [@b, c]\n", "Unquoted @b"),
        ("a: \"b\" c # d\n", "Unexpected c"),
        ("a: 'b's c'\n", "Unexpected s c'"),
        ("a: [b] c\n", "Unexpected c"),
        ("a: [b]]\n", "Unexpected ]"),
        ("a: [b}\n", "Unexpected }"),
        ("a: {\n  b: 1\n]\n", "Unexpected ]"),
        ("a: | b\n", "Unexpected b"),
        ("a: \"b\\w\"\n", "WrongEscape \\w"),
        ("a: \"\\x4g\"\n", "WrongEscape \\x4"),
        ("a: \"\\\u{1f9ea}\"\n", "WrongEscape \\\u{1f9ea}"),
        ("a: [\"\\w\"]\n", "WrongEscape \\w"),
        ("\"\\w\": 1\n", "WrongEscape \\w"),
        ("a: \"b\nc: 1\n", "MissingQuote |c: 1"),
        ("a: 'b", "MissingQuote a: 'b|"),
        ("a: 'b\n---\n", "MissingQuote |---"),
        ("- 'a\n- b\n", "MissingQuote |- b"),
        ("a: ['b, c]\nd: 1\n", "MissingQuote |d: 1"),
        ("a: \"b\n&c d: 1\n", "MissingQuote |&c d: 1"),
        ("a: \"b\n? c\n: d\n", "MissingQuote |? c"),
        ("a: [b\nc: 1\n", "MissingBracket |c: 1"),
        ("a: [b\n!c d: 1\n", "MissingBracket |!c d: 1"),
        ("a: {b: 1", "MissingBracket a: {b: 1|"),
        ("a: 1\n    b: 2\n", "WrongIndent     "),
        ("a:\n    b: 1\n  c: 2\n", "WrongIndent   "),
        ("  a: 1\nb: 2\n", "WrongIndent |b: 2"),
        ("a:\n  - b\n - c\n", "WrongIndent  "),
        ("- a\nb: 1\n", "WrongIndent |b: 1"),
        ("a: 1\n- b\n", "WrongIndent |- b"),
        ("a: b\n  c: d\n", "WrongIndent   "),
        ("a:\n\tb: 1\n", "WrongIndent \t"),
        ("a:\n  b: 1\n \tc: 2\n", "WrongIndent  \t"),
        ("a: 1\n \tb: 2\nc: 3\n", "WrongIndent  \t"),
        ("a: [1]\n \tb\n", "WrongIndent  \t"),
        ("a: 1\n\tb:\n  c: 2\nd: 3\n", "WrongIndent \t"),
        ("a: [[[[[[[1\n]]]]]]] b\n", "Unexpected b"),
        ("a: 1\nb # c\nd: 2\n", "MissingColon b| # c"),
        ("a: 1\n\"b\"\nd: 2\n", "MissingColon \"b\"|"),
        ("a:b\nc: 1\n", "MissingColon |c: 1"),
        ("a: \"b\"\n  c\n", "Unexpected c"),
        ("a: b # c\n  d\n", "Unexpected d"),
        ("a: |\n    b\n  c\n", "Unexpected c"),
    ] {
        assert_eq!(errors(source), [expected], "{source}")
    }
}
#[test]
fn one_mistake_does_not_hide_or_cause_another() {
    let source = "\
a: b: c
d: \"e
f: [g
  h: 1
  i: 2
j: 'k' l
  m
n: 1
";
    assert_eq!(
        errors(source),
        [
            "Unquoted b: c",
            "MissingQuote |f: [g",
            "MissingBracket |j: 'k' l",
            "Unexpected l"
        ]
    );
    // The lines of a wrong indentation agree with each other.
    assert_eq!(errors("a: 1\n  b: 2\n  c: 3\nd: 4\n"), ["WrongIndent   "]);
    assert_eq!(
        outline("a: \"b\nc:\n  d: 1\ne: 2\n"),
        "Entry a: \"b\nEntry c:\n  Entry d: 1\nEntry e: 2\n"
    )
}
#[test]
fn what_is_not_read_is_not_an_error() {
    // More brackets than a line remembers.
    assert!(errors("a: [[[[[[[[1\n]]]]]]]] b\n").is_empty());
    for source in [
        "a: &b\n  c: 1\nd: *b\ne:\n  <<: *b\n",
        "a: !!str 1\nb: !!map\n  c: 1\n",
        "a: *b # c\nd: *important*\n",
        "? a\n: b\n? - c\n  - d\n:\n- e\n- f: 1\n  \"g\" h\ni: 1\n",
        "- ? a\n  : b\n- c\n",
        "[a]: 1\n[b, c]: 2\n{d: e}: 3\nf: 4\n",
        "- [a]: 1\n  b: 2\n- c\n",
        "&a b: 1\n*a : 2\nc: 3\n",
        "- &a b\n- *a : 1\n  c: 2\n",
        "a: [&b \"c ] d\", !!str 'e, }', &f [g], {&h \"} \": 1}, &i\"j\", ? 'k ]']\nl: 1\n",
        "a: [&b \"c\n  d ]\"]\ne: 1\n",
        "%YAML 1.2\n---\na: 1\n",
        "a:\n \tb\nc: 1\n",
        "a: [b\n  'c, d\n  @e]\nf: 1\n",
        "a: 1\n\t# b\nc: 1\n",
        "a: [!<tag:b,2002:c> \"d ] e\"]\nf: 1\n",
        // js-yaml or saphyr-parser accept these.
        "a: {\n\t\"b\": 1,\n\t\"c\": 2\n}\nd: \"e\n\tf: g\"\n",
        "a: \"b\"#c\n",
        "--- a: 1\n",
        "a: \"b\nc\"\nd: [e,\nf]\n",
        // These have a line break that Textify doesn't end a line at.
        "a: b\rc: d\n  e: 1\nf\n",
        // Deeper than the columns it keeps.
        "a:\n                b:\n                  c: 1\n                d: 1\ne: 1\n",
    ] {
        assert_eq!(errors(source), [""; 0], "{source}")
    }
    // Half of a character is one unit of a wrong escape.
    let mut half = u("a: \"\\?\"");
    half[5] = 0xd800;
    let error = &Document::new(Yaml, &half).diagnostics()[0];
    assert_eq!(
        (error.kind, error.range.clone()),
        (YamlToken::WrongEscape, 4..6)
    );
    let deep = format!("a: {}\n  }}\nb: 1\n", "[".repeat(12));
    assert_eq!(errors(&deep), [""; 0])
}
#[test]
fn a_quoted_scalar_goes_on_until_its_quote() {
    let source = "a: \"b\n  c: d # e\n\n  f\" # g\nh: ['i\n  j', k]\nl: 1\n";
    let expected = "\
Entry a: \"b
  Value c: d # e
  Trivia
  Value f\" # g
Entry h: ['i
  Value j', k]
Entry l: 1
";
    assert_eq!(outline(source), expected);
    assert_eq!(errors(source), [""; 0])
}
#[test]
fn a_byte_order_mark_is_skipped_only_where_a_document_starts() {
    let mark = '\u{feff}';
    let line = |source: &str, i: usize| doc(source).line(i).unwrap().1.syntax;
    use textify_yaml::YamlSyntax::{Entry, Trivia};
    assert_eq!(line(&format!("{mark}# a\n"), 0).kind, Trivia);
    let indented = line(&format!("{mark}  a: 1\n"), 0);
    assert_eq!((indented.kind, indented.level), (Entry, 2));
    for start in ["", "# a\n", "a: 1\n...\n"] {
        let source = format!("{start}{mark}b: 1");
        let last = doc(&source).line_count() - 1;
        assert_eq!(first(&source, last), format!("Unknown({mark})"));
    }
    for start in ["a: 1\n", "---\n"] {
        let source = format!("{start}{mark}b: 1");
        assert_eq!(first(&source, 1), format!("Key({mark}b)"));
    }
}
/// The first token of a line.
fn first(source: &str, line: usize) -> String {
    let d = doc(source);
    let line = d.line(line).unwrap().1;
    let t = line.tokens.iter().next().unwrap();
    format!(
        "{:?}({})",
        t.kind,
        String::from_utf16_lossy(&line.source[..t.width])
    )
}
