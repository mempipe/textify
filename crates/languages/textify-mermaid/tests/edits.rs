//! An incremental edit must equal a fresh parse: lines, tokens, states and tree.
use std::sync::Arc;
use textify_mermaid::Mermaid;
use textify_syntax::{Document, Green};

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn same_tree(a: &Green<Mermaid>, b: &Green<Mermaid>) {
    assert_eq!((a.kind(), a.width()), (b.kind(), b.width()));
    assert_eq!(a.text(), b.text());
    assert_eq!(a.child_count(), b.child_count());
    for i in 0..a.child_count() {
        let ((p, x), (q, y)) = (a.child(i).unwrap(), b.child(i).unwrap());
        assert_eq!(p, q);
        same_tree(&x, &y)
    }
}
fn verify(d: &Document<Mermaid>, source: &[u16]) {
    let fresh = Document::new(Mermaid, source);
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
    assert_eq!(text, source);
    same_tree(d.green(), fresh.green())
}
fn replace(
    d: &Document<Mermaid>,
    text: &mut Vec<u16>,
    range: std::ops::Range<usize>,
    insert: &[u16],
) -> Document<Mermaid> {
    let next = d.edit(range.clone(), insert).unwrap();
    text.splice(range, insert.iter().copied());
    verify(&next, text);
    next
}

const SOURCES: &[&str] = &[
    "---\ntitle: Plan\nconfig:\n  theme: dark\n---\nmindmap\n  root((Plan))\n    a[A]\n    b\n",
    "---\ntext: |\n  mindmap\n  ---\nlist: [a,\n  b]\n---\nmindmap\n  root\n~~~\n---\n~~~\n  a\n",
    "---\r\ntitle: \"open\r\nmindmap\r\n  root\r\n    %% note\r\n    a\r\n",
    "mindmap\n  root\n---\n    a\n---\n",
    "---\n{title:\nmindmap\n}\n---\nmindmap\n  root\n    a\n",
    "%% c\n\ngantt\n  section S\n  T :a1, 2026-12-01, 3d\n",
    "flowchart LR\n  A[x] --> B\n---\nmindmap\n  root\n",
    "\u{a0}\n%%{init: {\n  \"theme\": \"dark\"\n}}%%\nmindmap\n  root\n    a\n",
];
/// Characters that open, close or move a construct.
const PIECES: &[&str] = &[
    " ",
    "\n",
    "\r\n",
    "-",
    "---",
    "---\n",
    "\n---\n",
    "mindmap",
    "mindmap\n",
    "gantt\n",
    "~~~\n",
    ":",
    ": ",
    "|",
    "|\n",
    "[",
    "]",
    "{",
    "{\n",
    "}",
    "(",
    "#",
    "%%",
    "%%{",
    "}%%",
    "\"",
    "\t",
    "x",
    "é",
    "  ",
];

#[test]
fn every_small_edit() {
    for source in SOURCES {
        let text = u(source);
        let d = Document::new(Mermaid, &text);
        verify(&d, &text);
        for at in 0..=text.len() {
            for piece in PIECES {
                replace(&d, &mut text.clone(), at..at, &u(piece));
            }
            for width in 1..=4 {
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
            let mut d = Document::new(Mermaid, &text);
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
        let mut d = Document::new(Mermaid, &text);
        for (i, unit) in full.iter().enumerate() {
            d = replace(&d, &mut text, i..i, &[*unit])
        }
        while !text.is_empty() {
            // From the front, so the frontmatter loses its opening first.
            d = replace(&d, &mut text, 0..1, &[])
        }
    }
}
#[test]
fn a_frontmatter_edit_leaves_the_diagram_alone() {
    let mut source =
        String::from("---\ntitle: Plan\nconfig:\n  theme: dark\n---\nmindmap\n  root\n");
    for i in 0..10_000 {
        source += &format!("    topic {i}\n      detail\n")
    }
    let mut text = u(&source);
    let d = Document::new(Mermaid, &text);
    let lines = d.line_count();
    let value = source.find("dark").unwrap();
    let next = replace(&d, &mut text.clone(), value..value + 4, &u("forest"));
    assert_eq!((next.rebuilt, next.lexed), (1, 1));
    for i in 5..lines {
        assert!(Arc::ptr_eq(d.line(i).unwrap().1, next.line(i).unwrap().1))
    }
    // A new line of frontmatter is the only line parsed.
    let next = replace(
        &d,
        &mut text.clone(),
        value + 5..value + 5,
        &u("  look: classic\n"),
    );
    assert_eq!((next.rebuilt, next.lexed), (1, 1));
    // Opening a block scalar parses the frontmatter under it, and stops after the closing line.
    let key = source.find("config:").unwrap() + 7;
    let next = replace(&d, &mut text.clone(), key..key, &u(" |"));
    let under = if cfg!(feature = "yaml") { 3 } else { 1 };
    assert_eq!((next.rebuilt, next.lexed), (under, under));
    // Without its closing line, the frontmatter takes the rest of the document.
    let close = source.find("---\nmindmap").unwrap();
    let open = replace(&d, &mut text, close..close + 4, &[]);
    assert_eq!((open.rebuilt, open.lexed), (lines - 5, lines - 5));
    assert_eq!(open.line_count(), lines - 1);
    // Without its opening line, its first line is the header of a diagram
    // Textify doesn't read, so every line below it is text.
    let none = replace(&d, &mut u(&source), 0..4, &[]);
    assert_eq!(none.rebuilt, lines - 1);
}
#[test]
fn changing_the_header() {
    let mut text = u("mindmap\n  root((Plan))\n    a[A]\n      b\n%% c\n");
    let mut d = Document::new(Mermaid, &text);
    let original = text.clone();
    // Each header is deleted one unit at a time, which leaves the next line
    // as the header for a while, and then the next one is typed.
    for header in ["gantt", "flowchart LR", "mindmap"] {
        let end = text.iter().position(|&c| c == 10).unwrap();
        for _ in 0..end {
            d = replace(&d, &mut text, 0..1, &[])
        }
        for (i, unit) in u(header).iter().enumerate() {
            d = replace(&d, &mut text, i..i, &[*unit])
        }
    }
    assert_eq!(text, original);
}
