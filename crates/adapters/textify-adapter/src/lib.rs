//! One outline and one JSON snapshot per Wasm instance. UTF-16, including unpaired surrogates.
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

#[cfg(feature = "lines")]
mod lines {
    use super::*;
    use textify_mermaid::{Mermaid, MermaidSyntax, MermaidToken};
    use textify_syntax::{Document, Kind, TokenKind};
    thread_local! {
     static OUTLINE:RefCell<Document<Mermaid>>=RefCell::new(Document::new(Mermaid,&[]));
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn open_outline() -> usize {
        OUTLINE.with(|d| {
            INPUT.with(|s| {
                let doc = Document::new(Mermaid, &s.borrow());
                let width = doc.width();
                *d.borrow_mut() = doc;
                width
            })
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn change(from: usize, to: usize) -> usize {
        OUTLINE.with(|d| {
            INPUT.with(|s| {
                let mut old = d.borrow_mut();
                let Some(doc) = old.edit(from..to, &s.borrow()) else {
                    return usize::MAX;
                };
                let width = doc.width();
                *old = doc;
                width
            })
        })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn outline_stat(i: usize) -> usize {
        OUTLINE.with(|d| {
            let d = d.borrow();
            match i {
                1 => d.line_count(),
                2 => d.rebuilt,
                3 => d.suffix,
                _ => usize::MAX,
            }
        })
    }

    /// The numbers that `openOutline` turns into names. Frontmatter came after the
    /// first tokens, so it follows them, with one number for every YAML line and
    /// one for every YAML token. Gantt charts came next: their lines, then their
    /// tokens. Those of sequence diagrams follow: their tokens, then their lines.
    /// Flowcharts add one of each.
    fn kind_id(k: Kind<MermaidToken, MermaidSyntax>) -> usize {
        let gantt = MermaidToken::Name.id() as usize;
        match k {
            Kind::Document => 0,
            Kind::Branch => 1,
            Kind::Node(MermaidSyntax::Item) => 2,
            Kind::Node(MermaidSyntax::Error) => 3,
            Kind::Node(MermaidSyntax::Trivia) => 4,
            Kind::Node(MermaidSyntax::Header) => 5,
            Kind::Node(MermaidSyntax::Delimiter) => 17,
            Kind::Node(MermaidSyntax::Yaml(_)) => 18,
            Kind::Token(MermaidToken::Yaml(_)) => 19,
            Kind::Node(MermaidSyntax::Section) => 20,
            Kind::Node(MermaidSyntax::Task) => 21,
            Kind::Node(MermaidSyntax::Directive) => 22,
            Kind::Node(MermaidSyntax::Participant) => 54,
            Kind::Node(MermaidSyntax::Message) => 55,
            Kind::Node(MermaidSyntax::Note) => 56,
            Kind::Node(MermaidSyntax::Block) => 57,
            Kind::Token(MermaidToken::Node) => 58,
            Kind::Node(MermaidSyntax::Nodes) => 59,
            Kind::Token(t) if (t.id() as usize) < gantt => 6 + t.id() as usize,
            Kind::Token(t) => 23 + t.id() as usize - gantt,
        }
    }
    // Return a path, starting at the token and ending at the document, in the
    // transfer buffer. Read before the next export or edit.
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
    use textify_json as json;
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
