//! Quotes, lists, tables, underlined headings and inline syntax. After every
//! edit, everything must equal a fresh parse.
use textify_markdown::Markdown;
use textify_syntax::{Document, Green, Kind};

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
type Nodes = Vec<(String, std::ops::Range<usize>, usize)>;
fn nodes(d: &Document<Markdown>, range: std::ops::Range<usize>) -> Nodes {
    let mut out = vec![];
    d.visit_nodes(range, &mut |kind, range, depth| {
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
/// Every group and inline element, indented, with its text.
fn show(source: &str) -> String {
    let text = u(source);
    let mut out = String::new();
    for (name, range, depth) in nodes(&Document::new(Markdown, &text), 0..text.len()) {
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
        r#"Quote "> - item\n>   more\n> - next"
  List "- item\n>   more\n> - next"
    Item "- item\n>   more"
      Paragraph "item\n>   more"
    Item "- next"
      Paragraph "next"
"#
    );
}
#[test]
fn a_line_stays_in_a_quote_without_its_mark() {
    assert_eq!(
        show("> text\nmore\n\nafter\n"),
        "Quote \"> text\\nmore\"\n  Paragraph \"text\\nmore\"\nTrivia \"\"\nParagraph \"after\"\n"
    );
}
#[test]
fn a_fence_and_a_list_in_an_item() {
    assert_eq!(
        show("- a\n  ```js\n  b\n  ```\n  1. c\n\n     d\n"),
        r#"List "- a\n  ```js\n  b\n  ```\n  1. c\n\n     d"
  Item "- a\n  ```js\n  b\n  ```\n  1. c\n\n     d"
    Paragraph "a"
    Branch "```js\n  b\n  ```"
      Fence "```js"
      Code "b"
      Fence "```"
    OrderedList "1. c\n\n     d"
      Item "1. c\n\n     d"
        Paragraph "c"
        Trivia ""
        Paragraph "d"
"#
    );
}
#[test]
fn the_next_line_makes_a_heading_or_a_table() {
    assert_eq!(
        show("a\nTitle\n===\nb\n"),
        r#"Branch "a\nTitle\n===\nb"
  SetextHeading "a\nTitle\n==="
  Paragraph "b"
"#
    );
    assert_eq!(
        show("| a | **b** |\n| - | :-: |\n| 1 | 2 |\n\n| a |\n| - | - |\n"),
        r#"Table "| a | **b** |\n| - | :-: |\n| 1 | 2 |"
  TableHeader "| a | **b** |"
    Cell "a"
    Cell "**b**"
      Strong "**b**"
  TableRow "| 1 | 2 |"
    Cell "1"
    Cell "2"
Trivia ""
Paragraph "| a |\n| - | - |"
"#
    );
}
#[test]
fn inline_syntax_spans_lines() {
    assert_eq!(
        show("> x **bold\n> still [a `]`\n> link](to \"it\") y** z\n"),
        r#"Quote "> x **bold\n> still [a `]`\n> link](to \"it\") y** z"
  Paragraph "x **bold\n> still [a `]`\n> link](to \"it\") y** z"
    Strong "**bold\n> still [a `]`\n> link](to \"it\") y**"
      Link "[a `]`\n> link](to \"it\")"
        CodeSpan "`]`"
"#
    );
    // Without its end, or across two paragraphs, it is text.
    assert_eq!(show("**a\n\nb**\n").matches("Strong").count(), 0);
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
fn verify(d: &Document<Markdown>, source: &[u16]) {
    let fresh = Document::new(Markdown, source);
    assert_eq!(d.line_count(), fresh.line_count());
    for i in 0..d.line_count() {
        let ((p, x), (q, y)) = (d.line(i).unwrap(), fresh.line(i).unwrap());
        assert_eq!((p, &x.source[..]), (q, &y.source[..]));
        assert_eq!((&x.tokens, x.syntax), (&y.tokens, y.syntax));
        assert_eq!((x.before(), x.after()), (y.before(), y.after()));
    }
    same_tree(d.green(), fresh.green());
    assert_eq!(nodes(d, 0..source.len()), nodes(&fresh, 0..source.len()));
}

const SOURCES: &[&str] = &[
    "> - item\n>   more\n> - next\n>\n> text\nlazy\n\n- a\n\n  - b\n    ```\n    c\n    ```\n  - d\n- e\n",
    "Title\n===\n\na\nb\n---\n| a | b |\n| - | - |\n| 1 | **2** |\nx\n\n1. a\n2. b\n   > c\n   d\n",
    "a **b\nc** [d](e\n) `f\ng` *h _i*_\n> # j\n> k\n> ===\n\n-\n\n  l\n-\n  m\n",
    "# A\n- ## B\n  c\n\n  ## D\n- e\n\n```mermaid\nmindmap\n  r\n    s\n```\n> ```mermaid\n> mindmap\n>   r[a\n>     s\n> ```\n\n    f\n",
];
const PIECES: &[&str] = &[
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
    "[",
    "](",
    ")",
    "\\",
    "x",
    " ",
    "\r\n",
    "\t",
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
                    let mut d = Document::new(Markdown, &text);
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
                        text.splice(from..to, insert);
                        verify(&d, &text);
                        // A range gives the same elements as the whole text does.
                        let a = random.below(text.len() + 1);
                        let b = (a + random.below(20)).min(text.len());
                        let mut whole = nodes(&d, 0..text.len());
                        whole.retain(|(_, r, _)| r.start <= b && a <= r.end);
                        whole[0].1 = 0..text.len();
                        assert_eq!(nodes(&d, a..b), whole);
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
