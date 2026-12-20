use super::*;
use std::cell::RefCell;
use textify_editor::Affinity;
use textify_markdown::MarkdownToken;
use textify_mermaid::MermaidToken;
use textify_syntax::{Diagnostic, TokenKind};
#[derive(Default)]
struct Host {
    doc: Option<Session>,
    map: Option<ChangeSet>,
    text: Vec<u16>,
    header: Vec<u32>,
    errors: Vec<u32>,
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
#[unsafe(no_mangle)]
pub extern "C" fn open_editor(kind: usize, owned: bool) -> usize {
    HOST.with_borrow_mut(|h| {
        let Some(d) = Session::with_storage(kind, &h.text, !owned) else {
            return BAD;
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
        if d.version() != version || !h.header.len().is_multiple_of(3) {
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
        let Ok(m) = d.apply(&items, origin) else {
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
/// Every error as its start, end and kind's number, after their count, from
/// one walk of the document. A kind's number is its token ID. Markdown reports
/// an error inside a fence or frontmatter by the kind Mermaid gives it, so
/// JavaScript names both alike.
#[unsafe(no_mangle)]
pub extern "C" fn errors() -> *const u32 {
    fn put<K: Copy>(out: &mut Vec<u32>, errors: &[Diagnostic<K>], id: impl Fn(K) -> u16) {
        for e in errors {
            out.extend([e.range.start as u32, e.range.end as u32, id(e.kind).into()])
        }
    }
    HOST.with_borrow_mut(|h| {
        let Host { doc, errors, .. } = h;
        let Some(d) = doc else {
            return std::ptr::null();
        };
        errors.clear();
        errors.push(0);
        match d {
            Session::Plain(_) => {}
            Session::Json(s) => put(errors, s.syntax().diagnostics(), TokenKind::id),
            Session::Mermaid(s) => put(errors, &s.syntax().diagnostics(), MermaidToken::id),
            Session::Markdown(s) => put(errors, &s.syntax().diagnostics(), |k| {
                match k {
                    MarkdownToken::Guest(k) => k,
                    MarkdownToken::Yaml(k) => MermaidToken::Yaml(k),
                    _ => unreachable!("Markdown's own tokens are never errors"),
                }
                .id()
            }),
        }
        errors[0] = ((errors.len() - 1) / 3) as u32;
        errors.as_ptr()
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
