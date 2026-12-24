//! Atomic edits over immutable, UTF-16 indexed document snapshots.
mod buffer;
pub use buffer::{Buffer, Chunk, TextSource};
use std::{ops::Range, sync::Arc};
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Affinity {
    Before,
    After,
}
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Origin {
    Local,
    Remote,
    Undo,
    Redo,
    Program,
}
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Error {
    Stale,
    Range,
    Overlap,
    Overflow,
    Syntax,
}
#[derive(Clone, Debug)]
pub struct Change<'a> {
    pub range: Range<usize>,
    pub insert: &'a [u16],
}
impl<'a> Change<'a> {
    pub fn new(range: Range<usize>, insert: &'a [u16]) -> Self {
        Self { range, insert }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub old: Range<usize>,
    pub new: Range<usize>,
}
#[derive(Clone, Debug)]
enum Spans {
    Single(Span),
    Many(Vec<Span>),
}
#[derive(Clone, Debug)]
pub struct ChangeSet {
    spans: Spans,
    old_len: usize,
    new_len: usize,
}
impl ChangeSet {
    /// Sorted old-document coordinates. Multiple insertions at one point
    /// appear in input order. Insertions precede a replacement at the same start.
    pub fn new(len: usize, changes: &[Change<'_>]) -> Result<Self, Error> {
        let (mut old, mut new) = (0, 0usize);
        let mut spans = Spans::Many(Vec::new());
        for c in changes {
            let r = &c.range;
            if r.start > r.end || r.end > len {
                return Err(Error::Range);
            }
            if r.start < old {
                return Err(Error::Overlap);
            }
            let start = new.checked_add(r.start - old).ok_or(Error::Overflow)?;
            new = start.checked_add(c.insert.len()).ok_or(Error::Overflow)?;
            old = r.end;
            let span = Span {
                old: r.clone(),
                new: start..new,
            };
            if changes.len() == 1 {
                spans = Spans::Single(span)
            } else if let Spans::Many(v) = &mut spans {
                v.push(span)
            }
        }
        let new_len = new.checked_add(len - old).ok_or(Error::Overflow)?;
        Ok(Self {
            spans,
            old_len: len,
            new_len,
        })
    }
    pub fn old_len(&self) -> usize {
        self.old_len
    }
    pub fn new_len(&self) -> usize {
        self.new_len
    }
    pub fn spans(&self) -> &[Span] {
        match &self.spans {
            Spans::Single(s) => std::slice::from_ref(s),
            Spans::Many(v) => v,
        }
    }
    /// Edges of replacements stay at their respective edges. Interior
    /// coordinates collapse to the chosen side. Affinity also disambiguates
    /// insertions at p, including runs of insertions at the same coordinate.
    fn resolve(&self, p: usize, side: Affinity, reverse: bool) -> Option<usize> {
        if p > if reverse { self.new_len } else { self.old_len } {
            return None;
        }
        let v = self.spans();
        let ranges = |i: usize| {
            if reverse {
                (&v[i].new, &v[i].old)
            } else {
                (&v[i].old, &v[i].new)
            }
        };
        let mut l = 0;
        let mut r = v.len();
        while l < r {
            let m = l + (r - l) / 2;
            let (s, _) = ranges(m);
            if s.start < p || (s.start == p && s.is_empty() && side == Affinity::After) {
                l = m + 1
            } else {
                r = m
            }
        }
        if l == 0 {
            return Some(p);
        }
        let (a, b) = ranges(l - 1);
        if p < a.end {
            return Some(if side == Affinity::Before {
                b.start
            } else {
                b.end
            });
        }
        Some(b.end + (p - a.end))
    }
    /// Add ranges of the text in which this change and those after it are made,
    /// but not yet those before it. They are kept last first and apart. Changes
    /// are made last first too, so most ranges go at the end.
    fn collect(&self, span: &Span, ranges: &[Range<usize>], out: &mut Vec<Range<usize>>) {
        let at = |p, side| match p >= span.old.start {
            true => p - span.old.start + span.new.start,
            false => self.map(p, side).unwrap(),
        };
        for r in ranges.iter().rev() {
            let r = at(r.start, Affinity::Before)..at(r.end, Affinity::After);
            let first = out.partition_point(|o| o.start > r.end);
            let past = out.partition_point(|o| o.end >= r.start);
            if first == past {
                out.insert(first, r)
            } else {
                out[first] = r.start.min(out[past - 1].start)..r.end.max(out[first].end);
                out.drain(first + 1..past);
            }
        }
    }
    pub fn map(&self, p: usize, side: Affinity) -> Option<usize> {
        self.resolve(p, side, false)
    }
    pub fn map_back(&self, p: usize, side: Affinity) -> Option<usize> {
        self.resolve(p, side, true)
    }
    /// Preserve the orientation of a selection. A caret follows inserted text.
    /// Nonempty selections include insertions at either edge.
    pub fn selection(&self, anchor: usize, head: usize) -> Option<(usize, usize)> {
        let left = Affinity::Before;
        let right = Affinity::After;
        Some((
            self.map(anchor, if anchor < head { left } else { right })?,
            self.map(head, if head < anchor { left } else { right })?,
        ))
    }
}
/// A syntax projection can be disabled entirely with S = ().
pub trait Projection: Sized {
    /// Opt in only if visit streams all source units, including trivia and errors.
    fn backing(self: &Arc<Self>) -> Option<Arc<dyn TextSource>> {
        None
    }
    type Language;
    fn open(language: Self::Language, source: &[u16]) -> Self;
    fn patch(&self, c: &Change<'_>) -> Option<Self>;
    /// What the last patch parsed again, as ranges of the new text. They include
    /// the change, and every token outside them is as before. After `open` that is
    /// all of the text. Without syntax there are none.
    fn changed(&self) -> &[Range<usize>];
}
impl Projection for () {
    type Language = ();
    fn open(_: (), _: &[u16]) {}
    fn patch(&self, _: &Change<'_>) -> Option<Self> {
        Some(())
    }
    fn changed(&self) -> &[Range<usize>] {
        &[]
    }
}
#[cfg(feature = "syntax")]
impl<L: textify_syntax::Language> Projection for textify_syntax::Document<L>
where
    textify_syntax::Document<L>: Send + Sync + 'static,
{
    fn backing(self: &Arc<Self>) -> Option<Arc<dyn TextSource>> {
        Some(self.clone())
    }
    type Language = L;
    fn open(lang: L, s: &[u16]) -> Self {
        Self::new(lang, s)
    }
    fn patch(&self, c: &Change<'_>) -> Option<Self> {
        self.edit(c.range.clone(), c.insert)
    }
    fn changed(&self) -> &[Range<usize>] {
        std::slice::from_ref(&self.changed)
    }
}
#[cfg(feature = "syntax")]
impl<G: textify_syntax::nested::Grammar> Projection for textify_syntax::nested::Document<G>
where
    textify_syntax::nested::Document<G>: Send + Sync + 'static,
{
    fn backing(self: &Arc<Self>) -> Option<Arc<dyn TextSource>> {
        Some(self.clone())
    }
    type Language = G;
    fn open(lang: G, s: &[u16]) -> Self {
        Self::new(lang, s)
    }
    fn patch(&self, c: &Change<'_>) -> Option<Self> {
        self.edit(c.range.clone(), c.insert)
    }
    fn changed(&self) -> &[Range<usize>] {
        &self.work().changed
    }
}
struct State<S> {
    buffer: Buffer,
    syntax: Arc<S>,
    changed: Vec<Range<usize>>,
    version: u64,
}
pub struct Snapshot<S = ()>(Arc<State<S>>);
impl<S> Clone for Snapshot<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
pub struct Transaction<'a, S> {
    base: &'a Snapshot<S>,
    pub origin: Origin,
    pub changes: &'a [Change<'a>],
}
pub struct Update<S> {
    pub snapshot: Snapshot<S>,
    pub mapping: ChangeSet,
    pub origin: Origin,
}
impl<S: Projection> Snapshot<S> {
    pub fn open(language: S::Language, source: &[u16]) -> Self {
        Self::open_with_storage(language, source, true)
    }
    /// Keep an independently readable rope when contiguous reads dominate.
    pub fn open_owned(language: S::Language, source: &[u16]) -> Self {
        Self::open_with_storage(language, source, false)
    }
    fn open_with_storage(language: S::Language, source: &[u16], share: bool) -> Self {
        let syntax = Arc::new(S::open(language, source));
        let buffer = match share.then(|| syntax.backing()).flatten() {
            Some(owner) => Buffer::shared(source, owner),
            None => Buffer::new(source),
        };
        Self(Arc::new(State {
            buffer,
            changed: syntax.changed().to_vec(),
            syntax,
            version: 0,
        }))
    }
    pub fn buffer(&self) -> &Buffer {
        &self.0.buffer
    }
    pub fn syntax(&self) -> &S {
        &self.0.syntax
    }
    pub fn version(&self) -> u64 {
        self.0.version
    }
    /// The ranges whose syntax may differ from the version before, in order and
    /// apart. Every token outside them is the same one, only moved, though what
    /// encloses it can differ. A range is empty where text or missing syntax
    /// went, or missing syntax appeared. A new document is one range, and plain
    /// text has none.
    pub fn changed(&self) -> &[Range<usize>] {
        &self.0.changed
    }
    pub fn transaction<'a>(
        &'a self,
        origin: Origin,
        changes: &'a [Change<'a>],
    ) -> Transaction<'a, S> {
        Transaction {
            base: self,
            origin,
            changes,
        }
    }
    pub fn apply(&self, tx: Transaction<'_, S>) -> Result<Update<S>, Error> {
        if !Arc::ptr_eq(&self.0, &tx.base.0) {
            return Err(Error::Stale);
        }
        let mapping = ChangeSet::new(self.buffer().len(), tx.changes)?;
        let origin = tx.origin;
        if tx.changes.is_empty() {
            return Ok(Update {
                snapshot: self.clone(),
                mapping,
                origin,
            });
        }
        let version = self.0.version.checked_add(1).ok_or(Error::Overflow)?;
        let mut buffer = self.buffer().clone();
        let mut syntax = self.0.syntax.clone();
        // All changes have pre-transaction coordinates. The source and index
        // advance together and are published atomically after all succeed.
        let mut changed = Vec::new();
        for (c, span) in tx.changes.iter().zip(mapping.spans()).rev() {
            syntax = Arc::new(syntax.patch(c).ok_or(Error::Syntax)?);
            mapping.collect(span, syntax.changed(), &mut changed);
            buffer = match buffer.is_shared() {
                true => buffer.reindex(
                    c.range.clone(),
                    c.insert,
                    syntax.backing().ok_or(Error::Syntax)?,
                ),
                false => buffer.edit(c.range.clone(), c.insert).ok_or(Error::Range)?,
            };
        }
        changed.reverse();
        let snapshot = Self(Arc::new(State {
            buffer,
            syntax,
            changed,
            version,
        }));
        Ok(Update {
            snapshot,
            mapping,
            origin,
        })
    }
}

#[cfg(feature = "syntax")]
impl<L: textify_syntax::Language> TextSource for textify_syntax::Document<L>
where
    textify_syntax::Document<L>: Send + Sync + 'static,
{
    fn visit(&self, r: Range<usize>, f: &mut dyn FnMut(&[u16])) {
        self.visit_text(r, f).expect("valid buffer range");
    }
    fn edited(&self, r: Range<usize>, s: &[u16]) -> Option<Arc<dyn TextSource>> {
        Some(Arc::new(self.edit(r, s)?))
    }
}

#[cfg(feature = "syntax")]
impl<G: textify_syntax::nested::Grammar> TextSource for textify_syntax::nested::Document<G>
where
    textify_syntax::nested::Document<G>: Send + Sync + 'static,
{
    fn visit(&self, r: Range<usize>, f: &mut dyn FnMut(&[u16])) {
        self.visit_text(r, f).expect("valid buffer range");
    }

    fn edited(&self, r: Range<usize>, s: &[u16]) -> Option<Arc<dyn TextSource>> {
        Some(Arc::new(self.edit(r, s)?))
    }
}
