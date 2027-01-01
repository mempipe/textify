use super::*;
use std::cell::RefCell;
use textify_editor::Affinity;
use textify_markdown::MarkdownSyntax;
use textify_mermaid::MermaidSyntax;
use textify_syntax::{Kind, TokenKind};
#[derive(Default)]
struct Host {
    doc: Option<Session>,
    /// Older versions that the host still has.
    kept: Vec<Option<Session>>,
    map: Option<ChangeSet>,
    /// Markdown with the extensions that the host recognizes.
    extended: Option<Markdown>,
    text: Vec<u16>,
    header: Vec<u32>,
    syntax: Vec<u32>,
    out: Vec<u16>,
}
thread_local! {static HOST:RefCell<Host>=RefCell::new(Host::default());}
const BAD: usize = usize::MAX;
#[unsafe(no_mangle)]
pub extern "C" fn input(n: usize) -> *mut u16 {
    HOST.with_borrow_mut(|h| {
        h.text.resize(n, 0);
        h.text.as_mut_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn header(n: usize) -> *mut u32 {
    HOST.with_borrow_mut(|h| {
        h.header.resize(n, 0);
        h.header.as_mut_ptr()
    })
}
/// Take the input as the names of extensions, for Markdown that is opened next. A
/// line break is between two parts of a name, and two are between names.
#[unsafe(no_mangle)]
pub extern "C" fn extend() -> usize {
    HOST.with_borrow_mut(|h| {
        let Ok(text) = String::from_utf16(&h.text) else {
            return BAD;
        };
        let mut names = vec![vec![]];
        for part in text.split('\n') {
            if part.is_empty() {
                names.push(vec![])
            } else {
                names.last_mut().unwrap().push(part)
            }
        }
        let names: Vec<_> = names.iter().map(|name| &name[..]).collect();
        h.extended = Some(Markdown::with_extensions(&names));
        0
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn open_editor(kind: usize, owned: bool) -> usize {
    HOST.with_borrow_mut(|h| {
        let d = match h.extended {
            Some(language) if kind == 2 => Session::markdown(language, &h.text, !owned),
            _ => match Session::with_storage(kind, &h.text, !owned) {
                Some(d) => d,
                None => return BAD,
            },
        };
        h.doc = Some(d);
        h.map = None;
        // Avoid keeping a second full-document allocation in the host.
        h.text = Vec::new();
        0
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn commit(version: u64, origin: usize) -> usize {
    HOST.with_borrow_mut(|h| {
        let Some(d) = h.doc.as_mut() else { return BAD };
        if !h.header.len().is_multiple_of(3) {
            return BAD;
        }
        let origin = match origin {
            0 => Origin::Local,
            1 => Origin::Remote,
            2 => Origin::Undo,
            3 => Origin::Redo,
            4 => Origin::Program,
            _ => return BAD,
        };
        let mut items = Vec::with_capacity(h.header.len() / 3);
        let mut input = h.text.as_slice();
        for triple in h.header.as_chunks::<3>().0 {
            let Some((ins, tail)) = input.split_at_checked(triple[2] as usize) else {
                return BAD;
            };
            items.push(Change::new(triple[0] as usize..triple[1] as usize, ins));
            input = tail;
        }
        if !input.is_empty() {
            return BAD;
        }
        let Ok(m) = d.apply_to(version, &items, origin) else {
            return BAD;
        };
        let n = m.new_len();
        h.map = Some(m);
        if h.text.capacity() > 4096 {
            h.text = Vec::new()
        }
        n
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn mapped(p: usize, after: bool, reverse: bool) -> usize {
    HOST.with_borrow(|h| {
        let Some(m) = &h.map else { return BAD };
        let a = if after {
            Affinity::After
        } else {
            Affinity::Before
        };
        if reverse {
            m.map_back(p, a)
        } else {
            m.map(p, a)
        }
        .unwrap_or(BAD)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn read_units(start: usize, end: usize) -> *const u16 {
    HOST.with_borrow_mut(|h| {
        if h.doc
            .as_ref()
            .unwrap()
            .buffer()
            .read_into(start..end, &mut h.out)
            .is_none()
        {
            return std::ptr::null();
        }
        h.out.as_ptr()
    })
}
// Where each language's kinds start in the tables of `kinds.mjs`: 128 numbers
// for its tokens, then 128 for its lines or groups.
const MARKDOWN: u32 = 0;
const MERMAID: u32 = 256;
const YAML: u32 = 512;
const JSON: u32 = 768;
const NODE: u32 = 128;
fn number(kind: Kind<Token, Node>, host: u32) -> u32 {
    match kind {
        Kind::Document => host + NODE,
        Kind::Branch => host + NODE + 1,
        Kind::Token(Token::Markdown(k)) => MARKDOWN + u32::from(k.id()),
        Kind::Token(Token::Mermaid(k)) => MERMAID + u32::from(k.id()),
        Kind::Token(Token::Yaml(k)) => YAML + u32::from(k.id()),
        Kind::Token(Token::Json(k)) => JSON + u32::from(k.id()),
        Kind::Node(Node::Markdown(k)) => {
            let n = match k {
                MarkdownSyntax::Heading => 2,
                MarkdownSyntax::Paragraph => 3,
                MarkdownSyntax::Code => 4,
                MarkdownSyntax::Fence => 5,
                MarkdownSyntax::Trivia => 6,
                MarkdownSyntax::Delimiter => 7,
                MarkdownSyntax::Quote => 8,
                MarkdownSyntax::List => 9,
                MarkdownSyntax::OrderedList => 10,
                MarkdownSyntax::Item => 11,
                MarkdownSyntax::Text => 12,
                MarkdownSyntax::SetextHeading => 13,
                MarkdownSyntax::Underline => 14,
                MarkdownSyntax::TableDelimiter => 15,
                MarkdownSyntax::TableRow => 16,
                MarkdownSyntax::Rule => 17,
                MarkdownSyntax::Indented => 18,
                MarkdownSyntax::Html => 19,
                MarkdownSyntax::HtmlBlock => 20,
                MarkdownSyntax::Table => 21,
                MarkdownSyntax::TableHeader => 22,
                MarkdownSyntax::Cell => 23,
                MarkdownSyntax::Definition => 24,
                MarkdownSyntax::Emphasis => 25,
                MarkdownSyntax::Strong => 26,
                MarkdownSyntax::Strikethrough => 27,
                MarkdownSyntax::CodeSpan => 28,
                MarkdownSyntax::Link => 29,
                MarkdownSyntax::Image => 30,
                MarkdownSyntax::Autolink => 31,
                MarkdownSyntax::WikiLink => 32,
                MarkdownSyntax::Embed => 33,
                MarkdownSyntax::Footnote => 34,
                MarkdownSyntax::FootnoteReference => 35,
                MarkdownSyntax::Hashtag => 36,
                MarkdownSyntax::Mention => 37,
                MarkdownSyntax::Extension => 38,
                MarkdownSyntax::Guest(k) => return number(Kind::Node(k.into()), host),
                MarkdownSyntax::Yaml(k) => return number(Kind::Node(k.into()), host),
            };
            MARKDOWN + NODE + n
        }
        Kind::Node(Node::Mermaid(k)) => {
            let n = match k {
                MermaidSyntax::Item => 2,
                MermaidSyntax::Error => 3,
                MermaidSyntax::Trivia => 4,
                MermaidSyntax::Header => 5,
                MermaidSyntax::Delimiter => 6,
                MermaidSyntax::Section => 7,
                MermaidSyntax::Task => 8,
                MermaidSyntax::Directive => 9,
                MermaidSyntax::Participant => 10,
                MermaidSyntax::Message => 11,
                MermaidSyntax::Note => 12,
                MermaidSyntax::Block => 13,
                MermaidSyntax::Nodes => 14,
                MermaidSyntax::Yaml(k) => return number(Kind::Node(k.into()), host),
            };
            MERMAID + NODE + n
        }
        Kind::Node(Node::Yaml(k)) => YAML + NODE + k as u32,
        Kind::Node(Node::Json(k)) => JSON + NODE + k as u32,
    }
}
fn host(d: &Session) -> u32 {
    match d {
        Session::Markdown(_) => MARKDOWN,
        _ => MERMAID,
    }
}
/// The path at a position, the tokens in a range or the errors in one. Each
/// element is its start, end and kind's number, after their count. Null for
/// plain text.
#[unsafe(no_mangle)]
pub extern "C" fn syntax(what: usize, from: usize, to: usize) -> *const u32 {
    HOST.with_borrow_mut(|h| {
        let Some(d) = &h.doc else {
            return std::ptr::null();
        };
        let found = match what {
            0 => d.path_at(from),
            1 => d.tokens(from..to),
            _ => d.diagnostics(from..to),
        };
        let Some(found) = found else {
            return std::ptr::null();
        };
        let host = host(d);
        h.syntax.clear();
        h.syntax.push(found.len() as u32);
        for e in found {
            let Range { start, end } = e.range;
            h.syntax
                .extend([start as u32, end as u32, number(e.kind, host)])
        }
        h.syntax.as_ptr()
    })
}
/// Each element of the tree that overlaps a range or touches it, as its start,
/// end, kind's number and depth, after their count. Null for plain text.
#[unsafe(no_mangle)]
pub extern "C" fn tree(from: usize, to: usize) -> *const u32 {
    HOST.with_borrow_mut(|h| {
        let Some((d, found)) = h.doc.as_ref().and_then(|d| Some((d, d.tree(from..to)?))) else {
            return std::ptr::null();
        };
        let host = host(d);
        h.syntax.clear();
        // Growing in steps would leave the module with more memory for good.
        h.syntax.reserve_exact(4 * found.len() + 1);
        h.syntax.push(found.len() as u32);
        for (depth, e) in found {
            let Range { start, end } = e.range;
            let kind = number(e.kind, host);
            h.syntax
                .extend([start as u32, end as u32, kind, depth as u32])
        }
        h.syntax.as_ptr()
    })
}
/// Keep the current version, and give its number.
#[unsafe(no_mangle)]
pub extern "C" fn keep() -> usize {
    HOST.with_borrow_mut(|h| {
        let free = h.kept.iter().position(Option::is_none);
        let i = free.unwrap_or_else(|| {
            h.kept.push(None);
            h.kept.len() - 1
        });
        h.kept[i] = h.doc.clone();
        i
    })
}
/// Make a kept version the current one. It stays kept.
#[unsafe(no_mangle)]
pub extern "C" fn restore(i: usize) {
    HOST.with_borrow_mut(|h| h.doc = h.kept[i].clone())
}
#[unsafe(no_mangle)]
pub extern "C" fn release(i: usize) {
    HOST.with_borrow_mut(|h| h.kept[i] = None)
}
/// The start and end of each changed range, after their count.
#[unsafe(no_mangle)]
pub extern "C" fn changed() -> *const u32 {
    HOST.with_borrow_mut(|h| {
        let changed = h.doc.as_ref().map_or(&[][..], Session::changed);
        h.syntax.clear();
        h.syntax.push(changed.len() as u32);
        for r in changed {
            h.syntax.extend([r.start as u32, r.end as u32])
        }
        h.syntax.as_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn query(what: usize, a: usize, b: usize) -> usize {
    HOST.with_borrow(|h| {
        let d = h.doc.as_ref()?;
        let buf = d.buffer();
        match what {
            0 => Some(buf.line_count()),
            1 => Some(buf.byte_len()),
            2 => buf.line_start(a),
            3 => Some(buf.line_col(a)?.0),
            4 => buf.offset(a, b),
            5 => buf.to_byte(a),
            6 => buf.to_utf16(a),
            _ => None,
        }
    })
    .unwrap_or(BAD)
}
