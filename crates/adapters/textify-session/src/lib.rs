//! Runtime language selection for hosts. Native clients can also use `Snapshot<S>` directly.
use std::ops::Range;
use textify_editor::{Buffer, Change, ChangeSet, Error, Origin, Projection, Snapshot};
use textify_markdown::Markdown;
use textify_mermaid::Mermaid;
use textify_syntax::Document;
mod syntax;
pub use syntax::{Element, Node, Token};
#[cfg(target_arch = "wasm32")]
mod wasm;
#[derive(Clone)]
pub enum Session {
    Plain(Snapshot<()>),
    Mermaid(Snapshot<Document<Mermaid>>),
    Markdown(Snapshot<Document<Markdown>>),
    Json(Snapshot<textify_json::Document>),
}
fn open<S: Projection>(l: S::Language, s: &[u16], share: bool) -> Snapshot<S> {
    if share {
        Snapshot::open(l, s)
    } else {
        Snapshot::open_owned(l, s)
    }
}
fn patch<S: Projection>(
    s: &mut Snapshot<S>,
    c: &[Change<'_>],
    origin: Origin,
) -> Result<ChangeSet, Error> {
    let u = s.apply(s.transaction(origin, c))?;
    *s = u.snapshot;
    Ok(u.mapping)
}
macro_rules! visit {
    ($v:expr,$s:ident,$op:expr) => {
        match $v {
            Self::Plain($s) => $op,
            Self::Mermaid($s) => $op,
            Self::Markdown($s) => $op,
            Self::Json($s) => $op,
        }
    };
}
impl Session {
    pub fn new(kind: usize, s: &[u16]) -> Option<Self> {
        Self::with_storage(kind, s, true)
    }
    pub fn with_storage(kind: usize, s: &[u16], share: bool) -> Option<Self> {
        Some(match kind {
            0 => Self::Plain(open((), s, share)),
            1 => Self::Mermaid(open(Mermaid, s, share)),
            2 => Self::markdown(Markdown, s, share),
            3 => Self::Json(open(textify_json::Json, s, share)),
            _ => return None,
        })
    }
    /// Markdown that can have extensions. See [`Markdown::with_extensions`].
    pub fn markdown(language: Markdown, s: &[u16], share: bool) -> Self {
        Self::Markdown(open(language, s, share))
    }
    pub fn version(&self) -> u64 {
        visit!(self, s, s.version())
    }
    /// What to read again after the last edit. See [`Snapshot::changed`].
    pub fn changed(&self) -> &[Range<usize>] {
        visit!(self, s, s.changed())
    }
    pub fn buffer(&self) -> &Buffer {
        visit!(self, s, s.buffer())
    }
    pub fn apply(&mut self, changes: &[Change<'_>], origin: Origin) -> Result<ChangeSet, Error> {
        visit!(self, s, patch(s, changes, origin))
    }
    /// Apply changes that were worked out from an earlier read. They are refused
    /// if the text has changed since that version.
    pub fn apply_to(
        &mut self,
        version: u64,
        changes: &[Change<'_>],
        origin: Origin,
    ) -> Result<ChangeSet, Error> {
        if version != self.version() {
            return Err(Error::Stale);
        }
        self.apply(changes, origin)
    }
    /// Expensive, intended for diagnostics and differential tests.
    pub fn syntax_source(&self) -> Vec<u16> {
        fn lines<L: textify_syntax::Language>(d: &Document<L>) -> Vec<u16> {
            (0..d.line_count())
                .flat_map(|i| d.line(i).unwrap().1.source.iter().copied())
                .collect()
        }
        match self {
            Self::Plain(s) => s.buffer().slice(0..s.buffer().len()).unwrap(),
            Self::Mermaid(s) => lines(s.syntax()),
            Self::Markdown(s) => lines(s.syntax()),
            Self::Json(s) => s.syntax().green().source(),
        }
    }
}
