//! What a reader takes from the tree must be what a YAML parser sees.
//! The reference is saphyr-parser, at the version in Cargo.lock.
use saphyr_parser::{Event, Parser, ScalarStyle};
use textify_syntax::{Document, Green, Kind};
use textify_yaml::{Yaml, YamlSyntax, YamlToken};

#[derive(Debug, PartialEq)]
enum Node {
    Null,
    Scalar(String),
    Map(Vec<(String, Node)>),
    Seq(Vec<Node>),
}

fn reference(source: &str) -> Vec<Node> {
    type Events<'a> = std::iter::Peekable<Parser<'a, saphyr_parser::StrInput<'a>>>;
    fn node(events: &mut Events) -> Node {
        match events.next().unwrap().unwrap().0 {
            Event::Scalar(text, ScalarStyle::Plain, ..) if text.is_empty() => Node::Null,
            Event::Scalar(text, ..) => Node::Scalar(text.into_owned()),
            Event::SequenceStart(..) => {
                let mut items = vec![];
                while !matches!(events.peek(), Some(Ok((Event::SequenceEnd, _)))) {
                    items.push(node(events))
                }
                events.next();
                Node::Seq(items)
            }
            Event::MappingStart(..) => {
                let mut pairs = vec![];
                while !matches!(events.peek(), Some(Ok((Event::MappingEnd, _)))) {
                    let Node::Scalar(key) = node(events) else {
                        panic!("a key that isn't a scalar")
                    };
                    pairs.push((key, node(events)))
                }
                events.next();
                Node::Map(pairs)
            }
            other => panic!("{other:?}"),
        }
    }
    let mut events = Parser::new_from_str(source).peekable();
    let mut documents = vec![];
    while let Some(event) = events.next() {
        if let Event::DocumentStart(_) = event.unwrap().0 {
            documents.push(node(&mut events))
        }
    }
    documents
}

struct Row {
    kind: YamlSyntax,
    indent: usize,
    text: String,
    tokens: Vec<(YamlToken, String)>,
    /// The lines inside this line's branch.
    inside: Vec<Row>,
}
type Piece = (YamlToken, String);

fn rows(group: &Green<Yaml>, from: usize) -> Vec<Row> {
    let line = |g: &Green<Yaml>, inside| {
        let Kind::Node(kind) = g.kind() else {
            unreachable!()
        };
        let tokens: Vec<_> = (0..g.child_count())
            .map(|i| g.child(i).unwrap().1)
            .map(|t| match t.kind() {
                Kind::Token(k) => (k, String::from_utf16(t.text().unwrap()).unwrap()),
                _ => unreachable!(),
            })
            .collect();
        let indent = tokens.iter().find(|t| t.0 == YamlToken::Indent);
        let indent = indent.map_or(0, |t| t.1.len());
        Row {
            kind,
            indent,
            text: String::from_utf16(g.text().unwrap()).unwrap(),
            tokens,
            inside,
        }
    };
    (from..group.child_count())
        .map(|i| group.child(i).unwrap().1)
        .map(|g| match g.kind() {
            Kind::Branch => line(&g.child(0).unwrap().1, rows(&g, 1)),
            _ => line(&g, vec![]),
        })
        .filter(|row| row.kind != YamlSyntax::Trivia || row.text.trim().is_empty())
        .collect()
}
fn significant(tokens: &[Piece]) -> Vec<&Piece> {
    use YamlToken::*;
    tokens
        .iter()
        .filter(|t| !matches!(t.0, Indent | Space | Comment | Eol) && t.1 != "\u{feff}")
        .collect()
}
fn unquote(s: &str) -> String {
    let inner = &s[1..s.len() - 1];
    if s.starts_with('\'') {
        inner.replace("''", "'")
    } else {
        inner.replace("\\\"", "\"")
    }
}
/// The text of a block scalar, for the simple cases the fixtures use: folded lines
/// that only join, and an indentation indicator only at the top.
fn block(header: &str, lines: &[Row]) -> String {
    let mut lines: Vec<&str> = lines.iter().map(|r| r.text.trim_end()).collect();
    while !header.contains('+') && lines.last() == Some(&"") {
        lines.pop();
    }
    let first = lines.iter().find(|l| !l.is_empty());
    let digit = header.chars().find_map(|c| c.to_digit(10));
    let indent = match digit {
        Some(digit) => digit as usize,
        None => first.map_or(0, |l| l.len() - l.trim_start().len()),
    };
    let lines: Vec<&str> = lines
        .iter()
        .map(|l| l.get(indent..).unwrap_or(""))
        .collect();
    let text = lines.join(if header.starts_with('|') { "\n" } else { " " });
    if header.contains('-') || text.is_empty() {
        text
    } else {
        text + "\n"
    }
}
fn flow(tokens: &mut std::iter::Peekable<std::vec::IntoIter<&Piece>>) -> Node {
    use YamlToken::*;
    let next = tokens.next().unwrap();
    let closed = |tokens: &mut std::iter::Peekable<std::vec::IntoIter<&Piece>>| {
        while tokens.next_if(|t| t.0 == Comma).is_some() {}
        tokens.next_if(|t| t.0 == Close).is_some()
    };
    match (next.0, next.1.as_str()) {
        (Scalar, text) => Node::Scalar(text.into()),
        (Quoted, text) => {
            let mut text = text.to_owned();
            while let Some(more) = tokens.next_if(|t| t.0 == Quoted) {
                text = text + " " + &more.1
            }
            Node::Scalar(unquote(&text))
        }
        (Open, "[") => {
            let mut items = vec![];
            while !closed(tokens) {
                items.push(flow(tokens))
            }
            Node::Seq(items)
        }
        (Open, _) => {
            let mut pairs = vec![];
            while !closed(tokens) {
                let Node::Scalar(key) = flow(tokens) else {
                    panic!("a key that isn't a scalar")
                };
                let colon = tokens.next_if(|t| t.0 == Colon).is_some();
                let empty = tokens.peek().is_none_or(|t| matches!(t.0, Comma | Close));
                let value = if colon && !empty {
                    flow(tokens)
                } else {
                    Node::Null
                };
                pairs.push((key, value))
            }
            Node::Map(pairs)
        }
        other => panic!("{other:?}"),
    }
}
/// A value that starts with `tokens` and continues in `inside`.
fn value(tokens: &[&Piece], inside: &[Row]) -> Node {
    use YamlToken::*;
    let Some(first) = tokens.first() else {
        return collection(inside);
    };
    // The lines of a scalar join with a space, in the cases the fixtures use.
    let joined = || {
        let more = inside.iter().flat_map(|row| significant(&row.tokens));
        let all: Vec<&str> = std::iter::once(*first)
            .chain(more)
            .map(|t| t.1.trim())
            .collect();
        all.join(" ")
    };
    match first.0 {
        Scalar => Node::Scalar(joined()),
        Quoted => Node::Scalar(unquote(&joined())),
        Block => Node::Scalar(block(&first.1, inside)),
        Open => {
            let rest = inside.iter().flat_map(|row| significant(&row.tokens));
            let all: Vec<&Piece> = tokens.iter().copied().chain(rest).collect();
            flow(&mut all.into_iter().peekable())
        }
        Dash => {
            let mut items = vec![value(&tokens[1..], &[])];
            items.extend(inside.iter().map(item));
            Node::Seq(items)
        }
        other => panic!("{other:?}"),
    }
}
fn pair(tokens: &[&Piece], inside: &[Row]) -> (String, Node) {
    let key = &tokens[0].1;
    let key = if key.starts_with(['"', '\'']) {
        unquote(key)
    } else {
        key.clone()
    };
    (key, value(&tokens[2..], inside))
}
fn entry(row: &Row) -> (String, Node) {
    pair(&significant(&row.tokens), &row.inside)
}
fn item(row: &Row) -> Node {
    let tokens = significant(&row.tokens);
    if tokens.get(1).is_none_or(|t| t.0 != YamlToken::Key) {
        return value(&tokens[1..], &row.inside);
    }
    // The entries below a `- key:` line are inside that line. Those at the
    // key's indentation are its siblings, and the lines before the first
    // sibling belong to the key.
    let column: usize = row
        .tokens
        .iter()
        .take_while(|t| t.0 != YamlToken::Key)
        .map(|t| t.1.len())
        .sum();
    let sibling = |r: &Row| r.kind == YamlSyntax::Entry && r.indent == column;
    let split = row.inside.iter().position(sibling);
    let (own, siblings) = row.inside.split_at(split.unwrap_or(row.inside.len()));
    let mut pairs = vec![pair(&tokens[1..], own)];
    pairs.extend(siblings.iter().map(entry));
    Node::Map(pairs)
}
fn collection(rows: &[Row]) -> Node {
    if let Some(at) = rows.iter().position(|r| r.kind != YamlSyntax::Trivia)
        && rows[at].kind == YamlSyntax::Value
    {
        return value(&significant(&rows[at].tokens), &rows[at + 1..]);
    }
    let rows: Vec<&Row> = rows
        .iter()
        .filter(|r| r.kind != YamlSyntax::Trivia)
        .collect();
    match rows.first().map(|r| r.kind) {
        None => Node::Null,
        Some(YamlSyntax::Entry) => Node::Map(rows.iter().map(|r| entry(r)).collect()),
        Some(YamlSyntax::Item) => Node::Seq(rows.iter().map(|r| item(r)).collect()),
        other => panic!("{other:?}"),
    }
}
fn read(source: &str) -> Vec<Node> {
    let units: Vec<u16> = source.encode_utf16().collect();
    let document = Document::new(Yaml, &units);
    let top = rows(document.green(), 0);
    let first = top.iter().position(|r| r.kind == YamlSyntax::Marker);
    let (implicit, marked) = top.split_at(first.unwrap_or(top.len()));
    let mut documents = vec![];
    if implicit.iter().any(|r| r.kind != YamlSyntax::Trivia) {
        documents.push(collection(implicit))
    }
    for row in marked.iter().filter(|r| r.text.starts_with("---")) {
        documents.push(value(&significant(&row.tokens)[1..], &row.inside))
    }
    documents
}

const FIXTURES: &[&str] = &[
    "title: Launch plan\nconfig:\n  theme: dark\n  layout:\n    spacing: 40\n\n# a note\nempty:\nlast: 1\n",
    "steps:\n- build\n- test\nmatrix:\n  - linux\n  - macos\nafter: done\n",
    "- name: a\n  items:\n    - 1\n    - 2\n  other: x\n- name: b\n  nested:\n    deep: true\n- plain\n-\n  alone: 1\n",
    "- key:\n    inner: 1\n  next: 2\n- list:\n  - a\n  - b\n  after: 3\n",
    "- - a\n  - b\n- - c\n",
    "\"quoted key\": 'it''s'\nurl: http://example.com:80/a#b\ntime: 12:30\nhash: a#b # comment\ncolon: \"a: b # c\"\n'k': \"say \\\"hi\\\"\"\n",
    "text: |\n  first\n\n    indented\n  last\nfolded: >-\n  one\n  two\nkeep: |-\n  x\nend: 1\n",
    "- |\n  in a list\n- note: |\n    in a map\n  after: 1\n",
    "flow: {a: 1, b: [x, \"y z\"], 'c':2}\nlist: [1, 2,\n  3,\n  4]\nlong: {\n  a: 1,\n  b: 2\n  }\nafter: 1\n",
    "[a, {b: c}]\n",
    "{\n  \"a\": [1, 2],\n  \"b\": null\n}\n",
    "---\na: 1\n---\n- x\n- y\n...\n",
    "key:\n  value on the next line\nother:\n  [1, 2]\n",
    "a: 1\r\nb:\r\n  - x\r\n  - y\r\nc: |\r\n  text\r\nd: 2\r\n",
    "café: 🧪 naïve\n键: 值\n",
    "my key: v\nspaced:    wide   \nneg: -1\ndot: .5\ntilde: ~x\nq: ?x\nminus: a - b\ntight: x:y\ndash-key: -x\n",
    "a: # only a comment\nb: | # header comment\n  text\nc: |+\n  kept\n\nd: >\n  folded\n  twice\n",
    "a:\n  b:\n    c:\n    - 1\n    - 2\n  d: 3\ne:\n- f: 1\n  g:\n  - h\n- i\n",
    "---\n# first\na: 1\n--- # second\nb: 2\n",
    "--- |\n  root text\n--- hello\n--- [1, 2]\n",
    "empty: []\nmap: {}\nnested: [[], {}, [a, ], ]\n",
    "list: [\n  a,\n  # inside\n  b\n]\nmap: {\n  k: v\n}\nnext: 1\n",
    "- [a,\n   b]\n- {k: [1,\n  2], j: 3}\n- x\n",
    "a:\n\n  b: 1\n\n\n  c: 2\n\nd: 3\n",
    "a: \"x\" # c\nb: 'y'   \n",
    "key: [\n  a\n]\nnext: {\n  b: 1\n}\nlast: 1\n",
    "a:\n-  c: 1\n   d: 2\nb:\tx\n",
    "key:\n  [a,\n  b]\nnext: {\"a\" :1, 'b' : [2]}\n",
    "[a,\nb]\n",
    "a: first\n  - second\nb: c\n  [d\n  | e\nf:\n  g\n  > h\n",
    "a: |2\n   text\n # comment\nb: >1\n  c\n",
    "a: |\n    text\n  # comment\nb: 1\n",
    "a:\n    |\n  text\nb:\n    [c,\n  d]\ne:\n    >-\n  f\n",
    "    [a,\n  b\n ]\n",
    "\u{feff}  a: 1\n  b: 2\n",
    "\u{feff}# a\nb: 1\n",
    "a: \"b\n  c: d\"\ne: 'f\n  ''g'\nh: ['i\n  j', k]\n",
];

#[test]
fn structure_matches_the_reference() {
    for source in FIXTURES {
        assert_eq!(read(source), reference(source), "{source}");
        assert_eq!(errors(source), [], "{source}")
    }
}
fn errors(source: &str) -> Vec<YamlToken> {
    let units: Vec<u16> = source.encode_utf16().collect();
    let errors = Document::new(Yaml, &units).diagnostics();
    errors.into_iter().map(|e| e.kind).collect()
}
/// A false error is worse than a missed one: something that trusts it would break
/// a file that was right.
#[test]
fn an_error_is_one_for_the_reference_too() {
    // Without a tab, which the reference allows in a few places that YAML doesn't.
    const PIECES: &[&str] = &[
        "\"", "'", "[", "]", "{", "}", ":", ": ", " ", "  ", "- ", "\n", "\n  ", "#", " #", ",",
        "@", "`", "|", ">", "\\", "&a ", "*", "%", "!", "? ", "x",
    ];
    // The fixtures have nothing that Textify doesn't read.
    const UNREAD: &str = "a: [&b \"c ] d\", !!str 'e, }']\n&f g: {&h 'i: }': *b}\n";
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut random = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    let mut found = 0;
    for _ in 0..40_000 {
        let mut source: Vec<char> = FIXTURES
            .get(random(FIXTURES.len() + 1))
            .unwrap_or(&UNREAD)
            .chars()
            .collect();
        for _ in 0..=random(3) {
            let at = random(source.len() + 1);
            let end = (at + random(3)).min(source.len());
            source.splice(at..end, PIECES[random(PIECES.len())].chars());
        }
        let source: String = source.into_iter().collect();
        let errors = errors(&source);
        // A line that looks like an entry ends an open quote or bracket. The
        // reference sometimes goes on, and finds the end further down.
        let forgotten =
            |k: &YamlToken| matches!(k, YamlToken::MissingQuote | YamlToken::MissingBracket);
        if !errors.is_empty() && !errors.iter().any(forgotten) {
            found += 1;
            let mut events = Parser::new_from_str(&source);
            assert!(
                events.any(|event| event.is_err()),
                "{source:?} has no {errors:?}"
            )
        }
    }
    assert!(found > 10_000, "{found}")
}
