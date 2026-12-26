//! One outline, one Markdown and one JSON snapshot per Wasm instance. UTF-16, including unpaired surrogates.
//! No raw pointer dereferences or JavaScript-specific dependencies.
use std::cell::RefCell;
thread_local! {
    static INPUT:RefCell<Vec<u16>>=const{RefCell::new(Vec::new())};
 static DUMP:RefCell<Vec<u32>>=const{RefCell::new(Vec::new())};
}
#[unsafe(no_mangle)]
pub extern "C" fn prepare(n: usize) -> *mut u16 {
    INPUT.with(|v| {
        let mut v = v.borrow_mut();
        v.resize(n, 0);
        v.as_mut_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dump_len() -> usize {
    DUMP.with(|v| v.borrow().len())
}
#[cfg(feature = "measure")]
#[unsafe(no_mangle)]
pub extern "C" fn live_bytes() -> usize {
    super::meter::live()
}

#[cfg(feature = "lines")]
mod lines {
    use super::*;
    use crate::lines::{
        Document, Markdown, MermaidSyntax, MermaidToken, Outline, OutlineWire, kind_id,
    };
    use textify_markdown::MarkdownSyntax as Md;
    use textify_syntax::Kind;
    thread_local! {
        static DOC:RefCell<Document<Markdown>>=RefCell::new(Document::new(Markdown,&[]));
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn apply(from: usize, to: usize) -> usize {
        DOC.with(|d| {
            INPUT.with(|s| {
                let mut doc = d.borrow_mut();
                let Some(next) = doc.edit(from..to, &s.borrow()) else {
                    return usize::MAX;
                };
                let n = next.rebuilt;
                *doc = next;
                n
            })
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn lines() -> usize {
        DOC.with(|d| d.borrow().line_count())
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn start(i: usize) -> usize {
        DOC.with(|d| d.borrow().line(i).map_or(usize::MAX, |x| x.0))
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn kind(i: usize) -> usize {
        DOC.with(|d| {
            d.borrow()
                .line(i)
                .map_or(0, |(_, row)| match row.syntax.kind {
                    Md::Heading => 1,
                    // One in a quote or an item can end without a closing line.
                    Md::Fence if row.after().stack.open().is_empty() => 2,
                    Md::Guest(MermaidSyntax::Header) => 3,
                    Md::Guest(MermaidSyntax::Item) => 4,
                    Md::Code => 5,
                    Md::Paragraph => 6,
                    Md::Trivia | Md::Guest(MermaidSyntax::Trivia) => 7,
                    _ => 8,
                })
        })
    }

    thread_local! {
     static OUTLINE:RefCell<Document<Outline>>=RefCell::new(Document::new(Outline,&[]));
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn open_outline() -> usize {
        OUTLINE.with(|d| {
            INPUT.with(|s| {
                let doc = Document::new(Outline, &s.borrow());
                let width = doc.width();
                *d.borrow_mut() = doc;
                width
            })
        })
    }
    fn transform(f: impl FnOnce(&Document<Outline>, &[u16]) -> Option<Document<Outline>>) -> usize {
        OUTLINE.with(|d| {
            INPUT.with(|s| {
                let mut old = d.borrow_mut();
                let Some(doc) = f(&old, &s.borrow()) else {
                    return usize::MAX;
                };
                let width = doc.width();
                *old = doc;
                width
            })
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn change(from: usize, to: usize) -> usize {
        transform(|doc, s| doc.edit(from..to, s))
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn replace_label(pos: usize) -> usize {
        transform(|doc, s| {
            let token = doc.red().token_at(pos)?;
            if token.green().kind() != Kind::Token(MermaidToken::Label) {
                return None;
            }
            doc.replace(&token, s)
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn outline_stat(i: usize) -> usize {
        OUTLINE.with(|d| {
            let d = d.borrow();
            match i {
                0 => d.width(),
                1 => d.line_count(),
                2 => d.rebuilt,
                3 => d.suffix,
                _ => usize::MAX,
            }
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn dump_ptr() -> *const u32 {
        OUTLINE.with(|d| {
            DUMP.with(|v| {
                let mut v = v.borrow_mut();
                *v = d.borrow().dump();
                v.as_ptr()
            })
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn walk() -> usize {
        OUTLINE.with(|d| d.borrow().walk())
    }

    // Return a path, starting at the token and ending at the document, in the
    // same transfer buffer as dump_ptr. Read before the next export or edit.
    #[unsafe(no_mangle)]
    pub extern "C" fn path_ptr(pos: usize) -> *const u32 {
        OUTLINE.with(|d| {
            DUMP.with(|v| {
                let d = d.borrow();
                let mut v = v.borrow_mut();
                v.clear();
                if let Some(token) = d.red().token_at(pos) {
                    let mut n = Some(&token);
                    while let Some(node) = n {
                        let r = node.range();
                        v.extend([
                            kind_id(node.green().kind()) as u32,
                            r.start as u32,
                            r.end as u32,
                            node.index() as u32,
                        ]);
                        n = node.parent();
                    }
                }
                v.as_ptr()
            })
        })
    }
}
#[cfg(feature = "json")]
mod json_api {
    use super::*;
    use crate::json;
    use textify_syntax::TokenKind;
    thread_local! {
        static JSON:RefCell<json::Document>=RefCell::new(json::Document::new(json::Json,&[]));
        static SOURCE:RefCell<Vec<u16>>=const{RefCell::new(Vec::new())};
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn json_open() -> usize {
        JSON.with(|d| {
            INPUT.with(|s| {
                let doc = json::Document::new(json::Json, &s.borrow());
                let width = doc.width();
                *d.borrow_mut() = doc;
                width
            })
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn json_edit(from: usize, to: usize) -> usize {
        JSON.with(|d| {
            INPUT.with(|s| {
                let mut doc = d.borrow_mut();
                let Some(next) = doc.edit(from..to, &s.borrow()) else {
                    return usize::MAX;
                };
                *doc = next;
                doc.width()
            })
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn json_stat(i: usize) -> usize {
        JSON.with(|d| {
            let doc = d.borrow();
            let w = doc.work();
            match i {
                0 => doc.width(),
                1 => doc.diagnostics().len(),
                2 => w.mode as usize,
                3 => w.submitted,
                4 => w.attempts,
                5 => w.ancestors,
                6 => w.old.start,
                7 => w.old.end,
                8 => w.new.end,
                9 => w.recovered as usize,
                _ => usize::MAX,
            }
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn json_diagnostics() -> *const u32 {
        JSON.with(|d| {
            DUMP.with(|v| {
                let mut v = v.borrow_mut();
                v.clear();
                for diag in d.borrow().diagnostics() {
                    v.extend([
                        diag.kind.id() as u32,
                        diag.range.start as u32,
                        diag.range.end as u32,
                    ])
                }
                v.as_ptr()
            })
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn json_path(pos: usize) -> *const u32 {
        JSON.with(|d| {
            DUMP.with(|v| {
                let d = d.borrow();
                let mut v = v.borrow_mut();
                v.clear();
                if let Some(token) = d.red().token_at(pos) {
                    let mut cur = Some(&token);
                    while let Some(node) = cur {
                        let id = match node.green().kind() {
                            textify_syntax::nested::Kind::Token(k) => k.id() as u32,
                            textify_syntax::nested::Kind::Node(k) => 32 + k as u32,
                        };
                        let r = node.range();
                        v.extend([id, r.start as u32, r.end as u32, node.index() as u32]);
                        cur = node.parent();
                    }
                }
                v.as_ptr()
            })
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn json_source() -> *const u16 {
        JSON.with(|d| {
            SOURCE.with(|v| {
                let mut v = v.borrow_mut();
                *v = d.borrow().green().source();
                v.as_ptr()
            })
        })
    }
}
