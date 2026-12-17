use super::*;
use std::cell::RefCell;
use textify_editor::Affinity;
#[derive(Default)]
struct Host {
    doc: Option<Session>,
    map: Option<ChangeSet>,
    text: Vec<u16>,
    header: Vec<u32>,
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
            7..=10 => {
                if let Session::Json(s) = d {
                    let errors = s.syntax().diagnostics();
                    Some(match what {
                        7 => errors.len(),
                        8 => errors.get(a)?.range.start,
                        9 => errors.get(a)?.range.end,
                        _ => errors.get(a)?.kind as usize,
                    })
                } else {
                    Some(0)
                }
            }
            _ => None,
        }
    })
    .unwrap_or(BAD)
}
