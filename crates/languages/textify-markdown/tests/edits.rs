//! An incremental edit must equal a fresh parse: lines, tokens, states, tree and diagnostics.
use std::sync::Arc;
use textify_markdown::Markdown;
use textify_syntax::{Document, Green};

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn same_tree(a: &Green<Markdown>, b: &Green<Markdown>) {
    assert_eq!((a.kind(), a.width()), (b.kind(), b.width()));
    assert_eq!(a.text(), b.text());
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
    assert_eq!(d.diagnostics(), fresh.diagnostics());
    same_tree(d.green(), fresh.green())
}
fn replace(
    d: &Document<Markdown>,
    text: &mut Vec<u16>,
    range: std::ops::Range<usize>,
    insert: &[u16],
) -> Document<Markdown> {
    let next = d.edit(range.clone(), insert).unwrap();
    text.splice(range, insert.iter().copied());
    verify(&next, text);
    next
}

const SOURCES: &[&str] = &[
    "---\na: x: y\nb: \"c\n  \\q d\ne: [f,\n  'g\n h: @i\n---\n# A\ntext\n",
    "```mermaid\n---\u{a0}\nx: 1\n---\u{a0}\nmindmap\nroot\n  a[\"`two\nlines`\"]\n  ::icon(x\n)\n  b[]\n\u{a0}%% [foo\n```\n",
    "```mermaid\nmindmap\nroot\n  a[\"x %%{init: {\n y: 1\n}}%%\"] %%{init: {\n```\n# Plan\n",
    "---\ntitle: Notes\ntags: [a,\n  b]\n---\n# Plan\n```mermaid\n---\ntitle: |\n  Plan\n---\nmindmap\n  root\n    a[A]\n```\ntext\n",
    "---\r\ntitle: \"open\r\n# Plan\r\n```mermaid\r\n---\r\nmindmap\r\n  root\r\n~~~\r\n---\r\n```\r\n---\r\n",
    "# Plan\n```\n---\ncode\n```\n```mermaid\nmindmap\n---\n  root\n```\n",
    "# Plan\n```mermaid\ngantt\n  section S\n  T :a1, 2026-12-01, 3d\n  U :after a1, 1d\n  weekday monday\n```\n",
    "\u{feff}---\na: 1\n---\n\u{feff}# A\ntext\n",
    "\u{feff}# A\n\u{feff}\n## B\n",
    "---\n# A\n\n- b\n--\n    c\n\n---\n# D\n---\n",
    "\u{feff}---\r\n# A\n--- \t\r\n---",
    "---\n\n# A\n```\nb\n--\n```\n",
    "a\n# A\n\n### B\nb\n```js\n# c\n\nd\n```\n\n## C\n```mermaid\nmindmap\n\n  r\n    s\n```\n# D\n```\n\ne\n",
    "```mermaid\nsequenceDiagram\n  par a\n    A->>B: x; opt b\n  and c\n  B->>\n  end; end\n```\n- b\n",
    "- ```mermaid\n  graph TD\n  subgraph a\n  A[\"x\n  y\"] --> B; subgraph b\n  end; end\n  C -->\n  ```\n",
    "> ~~~mermaid\n> sequenceDiagram\n> alt a\n> A->>B: x\n> end\n>",
    "- ~~~mermaid\n  sequenceDiagram alt\n  else\n~~~mermaid\nmindmap\n  r\n~~~\na\n",
    "> ~~~mermaid\n> mindmap\n>   r\n- > ~~~mermaid\n  > sequenceDiagram\n  > loop\n~~~mermaid\ngantt\n",
    "~~~~ mermaid a\n---\nx: 1\n---\nmindmap\n  r\n~~~\n    s[\"t\n```\n~~~~\n````mermaid \ngantt\n```\n  T :1d\n````\nb\n",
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
    "```",
    "```\n",
    "```mermaid\n",
    "mindmap\n",
    "gantt\n",
    "sequenceDiagram\n",
    "flowchart\n",
    "subgraph\n",
    "end\n",
    "> else b\n",
    "~~~\n",
    "~",
    "`",
    "mermaid",
    "#",
    "# ",
    "\n## ",
    ": ",
    ":",
    ",",
    "|",
    "[",
    "]",
    "\"",
    "'",
    "\\",
    "x",
    "é",
    "  ",
    "\u{feff}",
];

#[test]
fn every_small_edit() {
    for source in SOURCES {
        let text = u(source);
        let d = Document::new(Markdown, &text);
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
            let mut d = Document::new(Markdown, &text);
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
        let mut d = Document::new(Markdown, &text);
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
fn a_frontmatter_edit_leaves_the_rest_alone() {
    let mut source = String::from(
        "---\ntitle: Notes\n---\n# Plan\n```mermaid\n---\ntitle: Plan\n---\nmindmap\n  root\n",
    );
    for i in 0..5_000 {
        source += &format!("    topic {i}\n")
    }
    source += "```\n";
    for i in 0..5_000 {
        source += &format!("paragraph {i}\n")
    }
    let text = u(&source);
    let d = Document::new(Markdown, &text);
    for value in ["Notes", "Plan\n---\nmindmap"] {
        let at = source.find(value).unwrap();
        let next = replace(&d, &mut text.clone(), at..at + 1, &u("X"));
        assert_eq!(next.rebuilt, 1, "{value}");
        let line = d.line_index(at).unwrap();
        for i in (0..d.line_count()).filter(|&i| i != line) {
            assert!(Arc::ptr_eq(d.line(i).unwrap().1, next.line(i).unwrap().1))
        }
    }
}

#[test]
fn a_heading_edit_parses_one_line() {
    let mut source = String::from("# Plan\n");
    for i in 0..5_000 {
        source += &format!("## Part {i}\ntext\n```\ncode\n\n```\n")
    }
    let mut text = u(&source);
    let d = Document::new(Markdown, &text);
    // The parts are inside `# Plan`, then beside it, then inside it again.
    let beside = replace(&d, &mut text, 0..0, &u("#"));
    let inside = replace(&beside, &mut text, 0..1, &[]);
    for next in [&beside, &inside] {
        assert_eq!(next.rebuilt, 1);
    }
    let part = |d: &Document<Markdown>, path: &[usize]| {
        path.iter()
            .fold(d.green().clone(), |g, &i| g.child(i).unwrap().1)
    };
    assert!(part(&d, &[0, 4_000]).shares(&part(&beside, &[4_000])));
    assert!(part(&d, &[0, 4_000]).shares(&part(&inside, &[0, 4_000])));
}

#[cfg(feature = "mermaid")]
#[test]
fn a_broken_diagram_leaves_the_rest_alone() {
    let source = concat!(
        "# Plan\n```mermaid\nmindmap\n  root\n    a[Docs]\n    b\n```\nBetween\n",
        "```mermaid\ngantt\n  T :a1, 1d\n  U :1d\n```\nAfter\n",
    );
    let mut text = u(source);
    let mut d = Document::new(Markdown, &text);
    for (old, new, errors) in [
        ("Docs]", "Docs", 1),
        ("Between", "Middle", 1),
        ("T :a1", "T a1", 2),
        ("Middle", "Between", 2),
        ("After", "Last", 2),
        ("Docs", "Docs]", 1),
        ("Last", "After", 1),
        ("T a1", "T :a1", 0),
    ] {
        let at = String::from_utf16(&text).unwrap().find(old).unwrap();
        d = replace(&d, &mut text, at..at + old.len(), &u(new));
        assert_eq!(d.rebuilt, 1, "{old} to {new}");
        assert_eq!(d.diagnostics().len(), errors, "{old} to {new}");
    }
    assert_eq!(text, u(source));
}

#[cfg(feature = "mermaid")]
#[test]
fn a_word_argument_does_not_hide_a_label_closer_at_the_fence() {
    let mut text = u("```mermaid\nmindmap\nroot\n  a[\"start\n%%{init:\nend\"]\n    b\n");
    let open = Document::new(Markdown, &text);
    let at = text.len();
    let closed = replace(&open, &mut text, at..at, &u("```\nAfter\n"));
    assert!(closed.diagnostics().is_empty());
    assert!(open.diagnostics().is_empty());
}

#[cfg(feature = "mermaid")]
#[test]
fn a_fenced_gantt_comment_can_follow_a_word_without_a_closer() {
    let mut text = u("```mermaid\ngantt\n%%{wrap:\ntrue }%% % note\nTask :1d\n```\n");
    let d = Document::new(Markdown, &text);
    let at = d.line(3).unwrap().0 + "true ".len();
    let implicit = replace(&d, &mut text, at..at + 4, &[]);
    let restored = replace(&implicit, &mut text, at..at, &u("}%% "));
    for doc in [&d, &implicit, &restored] {
        assert!(doc.diagnostics().is_empty());
    }
}

#[cfg(feature = "mermaid")]
#[test]
fn a_directive_ends_at_the_fence_even_while_its_closer_is_broken() {
    use textify_markdown::MarkdownSyntax::{Fence, Paragraph};
    let mut text = u(concat!(
        "```mermaid\nmindmap\nroot\n  %%{init: {\n",
        "    \"themeVariables\": {\n      \"fontFamily\": \"A[foo\"\n    }\n  }}%%\n",
        "  a\n```\nAfter\n```mermaid\ngantt\nBroken\n```\n",
    ));
    let d = Document::new(Markdown, &text);
    let at = d.line(7).unwrap().0 + "  }}%".len();
    let open = replace(&d, &mut text, at..at + 1, &[]);
    let fixed = replace(&open, &mut text, at..at, &u("%"));
    for doc in [&d, &open, &fixed] {
        assert_eq!(doc.line(9).unwrap().1.syntax.kind, Fence);
        assert_eq!(doc.line(10).unwrap().1.syntax.kind, Paragraph);
        let errors = doc.diagnostics();
        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].range.start,
            doc.line(13).unwrap().0 + "Broken".len()
        );
    }
}

#[cfg(feature = "mermaid")]
#[test]
fn the_fence_ends_the_guest_exactly_once() {
    use textify_markdown::MarkdownSyntax::{Fence, Paragraph};
    for guest in [
        "---\r\nx: 1\r\n",
        "mindmap\n  a[\"🧪\n",
        "mindmap\n  ::icon(x\n",
    ] {
        let mut text = u(&format!("```mermaid\n{guest}"));
        let end = text.len();
        let open = Document::new(Markdown, &text);
        let errors = open.diagnostics();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].range, end..end);
        let closed = replace(
            &open,
            &mut text,
            end..end,
            &u("```\nAfter\n```mermaid\nmindmap\n  ok\n```\n"),
        );
        assert_eq!(closed.diagnostics(), errors);
        assert_eq!(closed.line(3).unwrap().1.syntax.kind, Fence);
        assert_eq!(closed.line(4).unwrap().1.syntax.kind, Paragraph);
        let len = text.len();
        let again = replace(&closed, &mut text, end..len, &[]);
        assert_eq!(again.diagnostics(), errors);
    }
}
