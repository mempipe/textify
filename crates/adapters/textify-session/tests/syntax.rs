//! What a session answers about syntax. The expected answers for each file in
//! `syntax/` are beside it. `packages/textify-wasm/test/syntax-test.mjs` reads
//! the same ones, so Rust and WebAssembly can't differ. To record new answers,
//! run this with `RECORD=1` and review the change.
// Lists of ranges, and some hold only one.
#![allow(clippy::single_range_in_vec_init)]
use std::{collections::HashSet, fmt::Write, fs, ops::Range, path::Path};
use textify_editor::{Affinity, Change, ChangeSet, Error, Origin};
use textify_json::JsonToken;
use textify_markdown::MarkdownToken;
use textify_session::{Element, Node, Session, Token};
use textify_syntax::{Green, Kind, Language, TokenKind, nested};

const PLAIN: usize = 0;
const MERMAID: usize = 1;
const MARKDOWN: usize = 2;
const JSON: usize = 3;
const FILES: [(&str, usize); 10] = [
    ("gantt.mmd", MERMAID),
    ("sequence.mmd", MERMAID),
    ("flow.mmd", MERMAID),
    ("mindmap.mmd", MERMAID),
    ("frontmatter.mmd", MERMAID),
    ("mistakes.mmd", MERMAID),
    ("notes.md", MARKDOWN),
    ("mistakes.md", MARKDOWN),
    ("broken.json", JSON),
    ("invalid.json", JSON),
];

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn name(kind: Kind<Token, Node>, host: usize) -> String {
    let host = ["plain", "mermaid", "markdown", "json"][host];
    match kind {
        Kind::Document => format!("{host}.Document"),
        Kind::Branch => format!("{host}.Branch"),
        Kind::Token(Token::Markdown(k)) => format!("markdown.{k:?}"),
        Kind::Token(Token::Mermaid(k)) => format!("mermaid.{k:?}"),
        Kind::Token(Token::Yaml(k)) => format!("yaml.{k:?}"),
        Kind::Token(Token::Json(k)) => format!("json.{k:?}"),
        Kind::Node(Node::Markdown(k)) => format!("markdown.{k:?}"),
        Kind::Node(Node::Mermaid(k)) => format!("mermaid.{k:?}"),
        Kind::Node(Node::Yaml(k)) => format!("yaml.{k:?}"),
        Kind::Node(Node::Json(k)) => format!("json.{k:?}"),
    }
}
/// Each token and the kinds that enclose it, then the errors.
fn answers(s: &Session, language: usize) -> String {
    let all = 0..s.buffer().len();
    let mut out = String::new();
    for e in s.tokens(all.clone()).unwrap() {
        write!(out, "{:?} {}", e.range, name(e.kind, language)).unwrap();
        if !e.range.is_empty() {
            let path = s.path_at(e.range.start).unwrap();
            assert_eq!(path[0], e);
            for around in &path[1..] {
                write!(out, " < {}", name(around.kind, language)).unwrap()
            }
        }
        out.push('\n')
    }
    out.push_str("errors\n");
    for e in s.diagnostics(all).unwrap() {
        writeln!(out, "{:?} {}", e.range, name(e.kind, language)).unwrap()
    }
    out
}
#[test]
fn answers_match_the_recorded_ones() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/syntax");
    for (file, language) in FILES {
        let source = fs::read_to_string(dir.join(file)).unwrap();
        let found = answers(&Session::new(language, &u(&source)).unwrap(), language);
        let recorded = dir.join(format!("{file}.txt"));
        if std::env::var_os("RECORD").is_some() {
            fs::write(&recorded, &found).unwrap()
        }
        assert_eq!(found, fs::read_to_string(recorded).unwrap(), "{file}");
    }
}
#[test]
fn every_token_is_recorded() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/syntax");
    let recorded: String = FILES
        .map(|(file, _)| fs::read_to_string(dir.join(format!("{file}.txt"))).unwrap())
        .concat();
    let names: HashSet<_> = recorded.split_whitespace().collect();
    let markdown = MarkdownToken::ALL.iter().map(|&k| Token::from(k));
    let json = JsonToken::ALL.iter().map(|&k| Token::from(k));
    // The tree has these as text.
    let lines = [MarkdownToken::More, MarkdownToken::Cells].map(Token::from);
    for kind in markdown.chain(json).filter(|k| !lines.contains(k)) {
        let name = name(Kind::Token(kind), PLAIN);
        assert!(names.contains(&*name), "no file has {name}");
    }
}
#[test]
fn plain_text_has_no_syntax() {
    let s = Session::new(PLAIN, &u("mindmap")).unwrap();
    assert_eq!(s.tokens(0..7), None);
    assert_eq!(s.diagnostics(0..7), None);
    assert_eq!(s.path_at(0), None);
    assert_eq!(s.tree(0..7), None);
    // A document with nothing to report is a different answer.
    for language in [MERMAID, MARKDOWN, JSON] {
        let s = Session::new(language, &[]).unwrap();
        assert_eq!(s.path_at(0), Some(vec![]));
        assert_eq!(s.path_at(1), None);
        assert_eq!(s.tokens(0..1), None);
        assert_eq!(s.diagnostics(0..1), None);
        assert_eq!(s.tree(0..0).unwrap()[0].1.range, 0..0);
    }
    let s = Session::new(MERMAID, &u("mindmap")).unwrap();
    assert_eq!(s.diagnostics(0..7), Some(vec![]));
}
#[test]
fn a_change_from_an_older_read_is_refused() {
    let mut s = Session::new(MERMAID, &u("mindmap\n  Docs\n  Demo\n")).unwrap();
    let version = s.version();
    let demo = s.path_at(17).unwrap()[0].range.clone();
    assert_eq!(demo, 17..21);
    let guides = u("Guides");
    s.apply_to(version, &[Change::new(10..14, &guides)], Origin::Local)
        .unwrap();
    let change = [Change::new(demo, &[])];
    let refused = s.apply_to(version, &change, Origin::Local);
    assert_eq!(refused.unwrap_err(), Error::Stale);
    assert_eq!(s.syntax_source(), u("mindmap\n  Guides\n  Demo\n"));
}

#[test]
fn json_tokens_go_on_after_the_error_list_ends() {
    let s = Session::new(JSON, &u(&format!("[{}1]", "@,".repeat(200)))).unwrap();
    assert_eq!(s.diagnostics(0..402).unwrap().len(), 128);
    assert_eq!(s.diagnostics(390..402), Some(vec![]));
    let invalid = |e: &Element| e.kind == Kind::Token(Token::Json(JsonToken::Invalid));
    let found = s.tokens(390..402).unwrap();
    assert_eq!(found.iter().filter(|e| invalid(e)).count(), 5);
}

/// The tree as the parser has it, one child at a time.
fn walked(s: &Session) -> Vec<(usize, Element)> {
    type Out = Vec<(usize, Element)>;
    fn lines<L: Language>(g: &Green<L>, start: usize, depth: usize, out: &mut Out)
    where
        L::Token: Into<Token>,
        L::Syntax: Into<Node>,
    {
        let kind = match g.kind() {
            Kind::Document => Kind::Document,
            Kind::Branch => Kind::Branch,
            Kind::Node(k) => Kind::Node(k.into()),
            Kind::Token(k) => Kind::Token(k.into()),
        };
        let range = start..start + g.width();
        out.push((depth, Element { kind, range }));
        for i in 0..g.child_count() {
            let (at, child) = g.child(i).unwrap();
            lines(&child, start + at, depth + 1, out)
        }
    }
    fn json(g: &nested::Green<textify_json::Json>, start: usize, depth: usize, out: &mut Out) {
        let kind = match g.kind() {
            nested::Kind::Node(k) => Kind::Node(Node::Json(k)),
            nested::Kind::Token(k) => Kind::Token(k.into()),
        };
        let range = start..start + g.width();
        out.push((depth, Element { kind, range }));
        for i in 0..g.child_count() {
            let (at, child) = g.child(i).unwrap();
            json(child, start + at, depth + 1, out)
        }
    }
    let mut out = Vec::new();
    match s {
        Session::Plain(_) | Session::Markdown(_) => unreachable!(),
        Session::Mermaid(s) => lines(s.syntax().green(), 0, 0, &mut out),
        Session::Json(s) => json(s.syntax().green(), 0, 0, &mut out),
    }
    out
}

#[test]
fn deep_topics_need_no_deep_stack() {
    let topics: String = (1..=1000).map(|n| " ".repeat(n) + "x\n").collect();
    let source = u(&format!("mindmap\n{topics}"));
    let session = Session::new(MERMAID, &source).unwrap();
    std::thread::scope(|scope| {
        let small = std::thread::Builder::new().stack_size(128 * 1024);
        let read = || session.tree(0..source.len()).unwrap();
        let tree = small.spawn_scoped(scope, read).unwrap().join().unwrap();
        // The last topic's text is in its line, in a thousand branches.
        assert_eq!(tree.iter().map(|e| e.0).max(), Some(1002));
    })
}

/// Pieces that complete, break and move the syntax of each language.
const PIECES: &[&str] = &[
    "\n",
    "---\n",
    "```\n",
    "```mermaid\n",
    "mindmap\n",
    "gantt\n",
    "  a[x]",
    "\"",
    "]",
    "%%{",
    "}%%",
    "T :1d",
    ":",
    ",",
    "# ",
    "🚀",
    "{",
    "}",
    "[",
    "1",
    " ",
    "\r\n",
    "x: |\n",
];
#[test]
fn edits_match_a_fresh_session() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/syntax");
    let mut seed = 0x1c000u32;
    let mut random = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as usize % n
    };
    for (file, language) in FILES {
        let source = u(&fs::read_to_string(dir.join(file)).unwrap());
        for share in [true, false] {
            let mut text = source.clone();
            let mut s = Session::with_storage(language, &text, share).unwrap();
            for _ in 0..400 {
                // Two changes at once, so the later one moves.
                let a = random(text.len() + 1);
                let b = (a + random(4)).min(text.len());
                let c = b + random(text.len() - b + 1);
                let (x, y) = (
                    u(PIECES[random(PIECES.len())]),
                    u(PIECES[random(PIECES.len())]),
                );
                s.apply(
                    &[Change::new(a..b, &x), Change::new(c..c, &y)],
                    Origin::Local,
                )
                .unwrap();
                text.splice(c..c, y);
                text.splice(a..b, x);
                let fresh = Session::with_storage(language, &text, share).unwrap();
                let all = 0..text.len();
                let tokens = s.tokens(all.clone()).unwrap();
                assert_eq!(Some(&tokens), fresh.tokens(all.clone()).as_ref());
                assert_eq!(s.diagnostics(all.clone()), fresh.diagnostics(all.clone()));
                let tree = s.tree(all.clone());
                assert_eq!(tree, fresh.tree(all));
                let mut tree = tree.unwrap();
                // Markdown also has what is inside its blocks.
                if language != MARKDOWN {
                    assert_eq!(tree, walked(&s))
                }
                // The tokens cover the text, with no gap or overlap.
                let mut end = 0;
                for e in &tokens {
                    assert_eq!(e.range.start, end);
                    end = e.range.end
                }
                assert_eq!(end, text.len());
                let from = random(text.len() + 1);
                let to = (from + random(80)).min(text.len());
                assert_eq!(s.tokens(from..to), fresh.tokens(from..to));
                assert_eq!(s.diagnostics(from..to), fresh.diagnostics(from..to));
                tree.retain(|(_, e)| e.range.start <= to && from <= e.range.end);
                assert_eq!(s.tree(from..to), Some(tree));
                let path = s.path_at(from).unwrap();
                assert_eq!(Some(&path), fresh.path_at(from).as_ref());
                assert!(path.iter().all(|e| e.range.contains(&from)));
                assert!(path.windows(2).all(|w| {
                    w[1].range.start <= w[0].range.start && w[0].range.end <= w[1].range.end
                }));
                // Leave the text about as long as it was.
                if text.len() > 2 * source.len() + 40 {
                    text = source.clone();
                    s = Session::with_storage(language, &text, share).unwrap()
                }
            }
        }
    }
}

/// `Session::tokens`, for tokens that an application keeps.
fn within(r: &Range<usize>, token: &Range<usize>) -> bool {
    if token.is_empty() {
        r.start <= token.start && token.end <= r.end
    } else {
        token.start < r.end && r.start < token.end
    }
}
/// Keep every token through an edit, and read only the changed ranges again.
fn follow(kept: Vec<Element>, s: &Session, map: &ChangeSet) -> Vec<Element> {
    let changed = s.changed();
    let mut kept: Vec<_> = kept
        .into_iter()
        .filter_map(|e| {
            let empty = e.range.is_empty();
            let start = map.map(e.range.start, Affinity::After)?;
            let end = match empty {
                true => start,
                false => map.map(e.range.end, Affinity::Before)?,
            };
            let deleted = !empty && start >= end;
            let range = start..end;
            (!deleted && !changed.iter().any(|r| within(r, &range)))
                .then_some(Element { range, ..e })
        })
        .collect();
    for r in changed {
        let at = kept.partition_point(|e| e.range.end <= r.start);
        kept.splice(at..at, s.tokens(r.clone()).unwrap());
    }
    kept
}
#[test]
fn reading_the_changed_ranges_is_enough() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/syntax");
    let mut seed = 0x14u32;
    let mut random = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as usize % n
    };
    let mut partial = [0; 4];
    for (file, language) in FILES {
        // Long enough that JSON edits leave items out.
        let part = fs::read_to_string(dir.join(file)).unwrap();
        let source = u(&match language {
            JSON => format!("[{}{part}]", "{\"id\": [1, true]}, ".repeat(40)),
            _ => part.repeat(3),
        });
        for share in [true, false] {
            let mut s = Session::with_storage(language, &source, share).unwrap();
            assert_eq!(s.changed(), [0..source.len()]);
            let mut kept = s.tokens(0..source.len()).unwrap();
            for _ in 0..400 {
                let mut from = random(s.buffer().len() + 1);
                let mut changes = Vec::new();
                for _ in 0..1 + random(3) {
                    let to = (from + random(4)).min(s.buffer().len());
                    // Now and then, put back what was there.
                    let insert = match random(8) {
                        0 => s.buffer().slice(from..to).unwrap(),
                        1 => vec![],
                        _ => u(PIECES[random(PIECES.len())]),
                    };
                    changes.push((from..to, insert));
                    from = to + random((s.buffer().len() - to).min(60) + 1);
                }
                let changes: Vec<_> = changes
                    .iter()
                    .map(|(r, insert)| Change::new(r.clone(), insert))
                    .collect();
                let map = s.apply(&changes, Origin::Local).unwrap();
                let len = s.buffer().len();
                kept = follow(kept, &s, &map);
                assert_eq!(kept, s.tokens(0..len).unwrap(), "{file} {changes:?}");
                let changed = s.changed();
                assert!(changed.windows(2).all(|w| w[0].end < w[1].start));
                assert!(changed.last().unwrap().end <= len);
                partial[language] += usize::from(changed != [0..len]);
                if len > 2 * source.len() + 40 {
                    s = Session::with_storage(language, &source, share).unwrap();
                    kept = s.tokens(0..source.len()).unwrap()
                }
            }
        }
    }
    assert!(partial[1..].iter().all(|&n| n > 200), "{partial:?}");
}
#[test]
fn changed_ranges_are_small_and_apart() {
    let edit = |language, text: &str, changes: &[(Range<usize>, &str)]| {
        let mut s = Session::new(language, &u(text)).unwrap();
        let inserts: Vec<_> = changes.iter().map(|c| u(c.1)).collect();
        let changes: Vec<_> = changes
            .iter()
            .zip(&inserts)
            .map(|(c, insert)| Change::new(c.0.clone(), insert))
            .collect();
        let kept = s.tokens(0..s.buffer().len());
        let map = s.apply(&changes, Origin::Local).unwrap();
        let kept = kept.map(|kept| follow(kept, &s, &map));
        assert_eq!(kept, s.tokens(0..s.buffer().len()));
        s.changed().to_vec()
    };
    let map = "mindmap\n  Docs\n  Demo\n  Test\n";
    assert_eq!(edit(PLAIN, map, &[(0..1, "x")]), []);
    assert_eq!(edit(MERMAID, map, &[(10..14, "Guides")]), [8..17]);
    // One line apart, in the text after both edits.
    let both = [(10..14, "Guides"), (24..28, "")];
    assert_eq!(edit(MERMAID, map, &both), [8..17, 24..27]);
    // Nothing is left of the line, or the same text is put back.
    assert_eq!(edit(MERMAID, map, &[(8..15, "")]), [8..8]);
    assert_eq!(edit(MERMAID, map, &[(12..14, "cs")]), [8..15]);
    assert_eq!(edit(JSON, "[10, 20]", &[(5..7, "20")]), [5..7]);
    assert_eq!(edit(JSON, "[10, 20]", &[(1..2, "3")]), [1..3]);

    for records in [100, 1_000, 10_000] {
        let text = format!("[{}{{}}]", "{\"id\": 1, \"ok\": true}, ".repeat(records));
        let len = text.len();
        // The last bracket has lost its pair.
        let changed = edit(JSON, &text, &[(0..1, "")]);
        assert!(changed.len() > 1 && changed[0].start == 0);
        assert_eq!(changed.last().unwrap().end, len - 1);
        assert!(changed.iter().map(|r| r.len()).sum::<usize>() < 200);
        // Or it never had one, and was reported at the end.
        let open = &text[..len - 1];
        let changed = edit(JSON, open, &[(0..1, "")]);
        assert!(changed.len() > 1 && changed[0].start == 0);
        assert_eq!(changed.last().unwrap(), &(len - 2..len - 2));
        let middle = records / 2 * 23 + 8;
        assert_eq!(
            edit(JSON, &text, &[(middle..middle + 1, "2")]),
            [middle..middle + 1]
        );
        let list = "mindmap\n".to_string() + &"  Docs\n".repeat(records);
        let at = 8 + records / 2 * 7;
        assert_eq!(edit(MERMAID, &list, &[(at + 3..at + 4, "a")]), [at..at + 7]);
    }
}
