//! An incremental edit must equal a fresh parse: lines, tokens, states and tree.
use textify_syntax::{Document, Green};
use textify_yaml::Yaml;

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn same_tree(a: &Green<Yaml>, b: &Green<Yaml>) {
    assert_eq!((a.kind(), a.width()), (b.kind(), b.width()));
    assert_eq!(a.text(), b.text());
    assert_eq!(a.child_count(), b.child_count());
    for i in 0..a.child_count() {
        let ((p, x), (q, y)) = (a.child(i).unwrap(), b.child(i).unwrap());
        assert_eq!(p, q);
        same_tree(&x, &y)
    }
}
fn verify(d: &Document<Yaml>, source: &[u16]) {
    let fresh = Document::new(Yaml, source);
    assert_eq!(d.line_count(), fresh.line_count());
    let mut text = vec![];
    for i in 0..d.line_count() {
        let ((p, x), (q, y)) = (d.line(i).unwrap(), fresh.line(i).unwrap());
        assert_eq!(p, q);
        assert_eq!(x.source[..], y.source[..]);
        assert_eq!(x.tokens, y.tokens);
        assert_eq!(x.syntax, y.syntax);
        assert_eq!((x.before(), x.after()), (y.before(), y.after()));
        text.extend_from_slice(&x.source)
    }
    assert_eq!(d.diagnostics(), fresh.diagnostics());
    assert_eq!(text, source);
    same_tree(d.green(), fresh.green())
}
fn replace(
    d: &Document<Yaml>,
    text: &mut Vec<u16>,
    range: std::ops::Range<usize>,
    insert: &[u16],
) -> Document<Yaml> {
    let next = d.edit(range.clone(), insert).unwrap();
    text.splice(range, insert.iter().copied());
    verify(&next, text);
    next
}

const SOURCES: &[&str] = &[
    "a: 1\nb:\n  c: x # y\n  d:\n  - 1\n  - k: v\n    l: w\ne: 3\n",
    "key: |\n  text\n\n   more\n  # text\nnext: >-\n  folded\nlast: 1\n",
    "key: [a,\n  b, {c: 1},\n# note\n  \"d\"]\nmap: {\n  k: 'v'\n}\nnext: 1\n",
    "---\na: \"q\"\n--- |\n text\n...\n- &x b\n- *x\n",
    "a: \"b\n  c\" d\ne: ['f\n  g', h}\ni: \"j\nk: |2\n   l\n # m\nn: \"\\w\"\n",
    "a:\n    b: 1\n  c: 2\n- d\ne: f: g\nh\n\ti: 1\n? j\n: k\nl: @m\n",
    "a:\r\n  - b: |\r\n      t\r\n    c: [1,\r\n      2]\r\n\td: 1\r\n? e\r\n",
];
/// Characters that open, close or move a construct.
const PIECES: &[&str] = &[
    " ", "\n", "\r\n", ":", ": ", "- ", "#", " #", "\"", "'", "[", "]", "{", "}", ",", "|", ">",
    "-", ".", "&", "*", "!", "?", "\t", "x", "é", "\u{feff}", "  ", "a: |\n", "---\n", "\\", "@",
    "\r",
];

#[test]
fn every_small_edit() {
    for source in SOURCES {
        let text = u(source);
        let d = Document::new(Yaml, &text);
        verify(&d, &text);
        for at in 0..=text.len() {
            for piece in PIECES {
                replace(&d, &mut text.clone(), at..at, &u(piece));
            }
            for width in 1..=3 {
                if at + width <= text.len() {
                    replace(&d, &mut text.clone(), at..at + width, &[]);
                    replace(&d, &mut text.clone(), at..at + width, &u("-"));
                }
            }
        }
    }
}
#[test]
fn streams_of_edits() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut random = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below.max(1) as u64) as usize
    };
    for source in SOURCES {
        for _ in 0..40 {
            let mut text = u(source);
            let mut d = Document::new(Yaml, &text);
            for _ in 0..120 {
                let from = random(text.len() + 1);
                let width = if random(3) == 0 { random(6) } else { 0 };
                let to = (from + width).min(text.len());
                let insert = match random(4) {
                    0 => vec![],
                    // Text taken from elsewhere moves whole constructs, which single pieces don't.
                    1 => {
                        let start = random(text.len() + 1);
                        text[start..(start + random(12)).min(text.len())].to_vec()
                    }
                    _ => u(PIECES[random(PIECES.len())]),
                };
                d = replace(&d, &mut text, from..to, &insert)
            }
        }
    }
}
#[test]
fn typing_and_deleting_a_document() {
    for source in SOURCES {
        let full = u(source);
        let mut text = vec![];
        let mut d = Document::new(Yaml, &text);
        for (i, unit) in full.iter().enumerate() {
            d = replace(&d, &mut text, i..i, &[*unit])
        }
        while !text.is_empty() {
            // From the front, so every construct loses its opening first.
            d = replace(&d, &mut text, 0..1, &[])
        }
    }
}
#[test]
fn an_edit_parses_the_lines_it_affects() {
    let mut source = String::new();
    for i in 0..2000 {
        source += &format!("k{i}:\n  a: 1\n  b:\n    - x\n    - y\n")
    }
    let mut text = u(&source);
    let d = Document::new(Yaml, &text);
    let at = source.find("k1000:").unwrap();
    let value = at + "k1000:\n  a: ".len();
    // An unfinished line elsewhere doesn't widen the work.
    let d = replace(&d, &mut text, 5..5, &u(" \"open"));
    let next = replace(&d, &mut text.clone(), value + 6..value + 7, &u("22"));
    assert_eq!(next.rebuilt, 1);
    // The next entry shows that the quote was forgotten, and ends it.
    let next = replace(&d, &mut text.clone(), value + 6..value + 7, &u("\"2"));
    assert_eq!(next.rebuilt, 2);
    // Opening a block scalar or a flow collection parses the lines it covers.
    let end = at + 6 + "k1000:".len();
    for open in [" |", " ["] {
        let opened = replace(&d, &mut text.clone(), end..end, &u(open));
        assert_eq!(opened.rebuilt, 6, "{open}");
        let mut text = text.clone();
        text.splice(end..end, u(open));
        let closed = replace(&opened, &mut text, end..end + 2, &[]);
        assert_eq!(closed.rebuilt, 6, "{open}")
    }
}
