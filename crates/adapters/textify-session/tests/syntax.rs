//! What a session answers about syntax. The expected answers for each file in
//! `syntax/` are beside it. `packages/textify-wasm/test/syntax-test.mjs` reads
//! the same ones, so Rust and WebAssembly can't differ. To record new answers,
//! run this with `RECORD=1` and review the change.
use std::{collections::HashSet, fmt::Write, fs, path::Path};
use textify_editor::{Change, Error, Origin};
use textify_json::JsonToken;
use textify_markdown::MarkdownToken;
use textify_session::{Element, Node, Session, Token};
use textify_syntax::{Kind, TokenKind};

const PLAIN: usize = 0;
const MERMAID: usize = 1;
const MARKDOWN: usize = 2;
const JSON: usize = 3;
const FILES: [(&str, usize); 6] = [
    ("gantt.mmd", MERMAID),
    ("mindmap.mmd", MERMAID),
    ("frontmatter.mmd", MERMAID),
    ("notes.md", MARKDOWN),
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
    for kind in markdown.chain(json) {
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
    // A document with nothing to report is a different answer.
    for language in [MERMAID, MARKDOWN, JSON] {
        let s = Session::new(language, &[]).unwrap();
        assert_eq!(s.path_at(0), Some(vec![]));
        assert_eq!(s.path_at(1), None);
        assert_eq!(s.tokens(0..1), None);
        assert_eq!(s.diagnostics(0..1), None);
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
                assert_eq!(s.diagnostics(all.clone()), fresh.diagnostics(all));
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
