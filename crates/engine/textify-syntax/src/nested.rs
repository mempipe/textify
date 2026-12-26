//! Grammar-directed recursive syntax. All positions are UTF-16 code units.
//! Physical lines have no role in node boundaries or invalidation.
// Lists of ranges, and some hold only one.
#![allow(clippy::single_range_in_vec_init)]
pub use crate::Diagnostic;
use crate::{
    TokenKind,
    language::within,
    pages::{self, Pack, Page, Runs, Text},
    sequence::{self, Piece, Seq},
};
use std::{fmt::Debug, ops::Range, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind<K, N> {
    Token(K),
    Node(N),
}
pub type ElementKind<G> = Kind<<G as Grammar>::Token, <G as Grammar>::Node>;

/// Text must be read from left to right. The only unit a grammar may look at
/// past [`Builder::remaining`] is [`Builder::after`].
///
/// An edit parses the document from its start, but leaves out runs of list
/// items it doesn't touch. [`Builder::reuse`] puts one back. So how an item is
/// read may depend on its own text and the groups it is in. An item with an
/// error in it may also depend on what follows, up to the first unit of the
/// next item.
///
/// Every token that [`Builder::issue`] makes must satisfy
/// [`TokenKind::is_error`].
pub trait Grammar: Copy {
    type Token: TokenKind;
    type Node: Copy + Eq + Debug;
    type Entry: Copy;
    /// The most groups an item and what is in it can be in and still be read the
    /// same.
    const DEPTH: usize;
    fn root(self) -> Self::Entry;
    /// Parse the entire selected input or return the first error offset.
    fn parse(self, entry: Self::Entry, b: &mut Builder<'_, Self>) -> Result<(), usize>;
    /// Optional recovery of a whole document after strict parsing fails. Emit
    /// at least one issue on success.
    fn recover(self, _b: &mut Builder<'_, Self>) -> bool {
        false
    }
    /// Lossless fallback for a malformed root.
    fn error_kinds(self) -> (Self::Node, Self::Token);
    /// Safe entry point for a single token in its parent. Return one only if the
    /// rest of the tree and its errors stay the same, whatever the token becomes,
    /// unless an error touches it. So recovery must not judge other text by which
    /// value follows it.
    fn restart(self, _parent: &Green<Self>, _index: usize) -> Option<Self::Entry> {
        None
    }
    /// Whether a child is an item of a list and directly follows a separator or
    /// the list's opening bracket. Runs of items start and end at one, so an item
    /// has at least one unit.
    fn item(self, _parent: &Green<Self>, _index: usize) -> bool {
        false
    }
    /// Whether two kinds of list read items without errors, and all that is
    /// between them, the same way.
    fn alike(a: Self::Node, b: Self::Node) -> bool {
        a == b
    }
}

#[derive(Clone)]
pub struct Green<G: Grammar>(Data<G>);
#[derive(Clone)]
enum Data<G: Grammar> {
    Token(G::Token, u16, u16, Page),
    Group(G::Node, Seq<Green<G>>),
}
impl<G: Grammar> Piece for Green<G> {
    type Breaks = ();
    fn width(&self) -> usize {
        self.width()
    }
}
impl<G: Grammar> Green<G> {
    fn token(kind: G::Token, t: Text) -> Self {
        Self(Data::Token(kind, t.start, t.size, t.page))
    }
    fn group(n: G::Node, v: &[Self]) -> Self {
        Self(Data::Group(n, sequence::bulk(v)))
    }
    pub fn kind(&self) -> ElementKind<G> {
        match &self.0 {
            Data::Group(n, _) => Kind::Node(*n),
            Data::Token(k, ..) => Kind::Token(*k),
        }
    }
    pub fn width(&self) -> usize {
        match &self.0 {
            Data::Token(_, _, n, p) => pages::width(p, *n),
            Data::Group(_, s) => sequence::width(s),
        }
    }
    pub fn text(&self) -> Option<&[u16]> {
        match &self.0 {
            Data::Token(_, a, n, p) => Some(pages::slice(p, *a, *n)),
            _ => None,
        }
    }
    /// Identity for shared groups or the same span on a shared page.
    pub fn shares(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Data::Group(a, Some(x)), Data::Group(b, Some(y))) => a == b && Arc::ptr_eq(x, y),
            (Data::Token(a, i, m, x), Data::Token(b, j, n, y)) => {
                a == b && i == j && m == n && Arc::ptr_eq(x, y)
            }
            _ => std::ptr::eq(self, other),
        }
    }
    pub fn child_count(&self) -> usize {
        if let Data::Group(_, s) = &self.0 {
            sequence::len(s)
        } else {
            0
        }
    }
    pub fn child(&self, i: usize) -> Option<(usize, &Self)> {
        if let Data::Group(_, Some(s)) = &self.0
            && i < s.count
        {
            Some(sequence::at(s, i))
        } else {
            None
        }
    }
    pub fn covering(&self, pos: usize) -> Option<usize> {
        if let Data::Group(_, Some(s)) = &self.0
            && pos < s.width
        {
            Some(sequence::locate(s, pos))
        } else {
            None
        }
    }
    pub fn source(&self) -> Vec<u16> {
        let mut s = Vec::with_capacity(self.width());
        self.append(&mut s);
        s
    }
    fn append(&self, out: &mut Vec<u16>) {
        match &self.0 {
            Data::Group(_, s) => {
                sequence::visit(s, &mut |child| {
                    child.append(out);
                    true
                });
            }
            _ => out.extend_from_slice(self.text().unwrap()),
        }
    }
    fn visit(
        &self,
        start: usize,
        depth: usize,
        range: &Range<usize>,
        f: &mut dyn FnMut(ElementKind<G>, Range<usize>, usize),
    ) {
        f(self.kind(), start..start + self.width(), depth);
        if let Data::Group(_, s) = &self.0 {
            sequence::visit_touching(s, start, range, &mut |child, at| {
                child.visit(at, depth + 1, range, f)
            })
        }
    }
    fn boundary(&self, i: usize) -> Option<usize> {
        if i == self.child_count() {
            Some(self.width())
        } else {
            self.child(i).map(|x| x.0)
        }
    }
    fn replace_child(&self, i: usize, child: Self) -> Self {
        let Data::Group(n, Some(s)) = &self.0 else {
            unreachable!()
        };
        Self(Data::Group(*n, Some(sequence::replace(s, i, child))))
    }
    /// Some of the children, as they are stored.
    fn run(&self, r: Range<usize>) -> Seq<Self> {
        let Data::Group(_, seq) = &self.0 else {
            return None;
        };
        let (rest, _) = sequence::split(seq.clone(), r.end);
        sequence::split(rest, r.start).1
    }
}

/// An open document lists its first problems only.
const MAX_DIAGNOSTICS: usize = 128;
/// Items that an edit leaves out of the text it parses.
struct Hole<'a, G: Grammar> {
    /// Where they go in that text.
    at: usize,
    parent: &'a Green<G>,
    /// Where the parent starts in the old text.
    start: usize,
    items: Range<usize>,
    run: Seq<Green<G>>,
    /// Where they are in the old text.
    old: Range<usize>,
    /// The kinds of the groups they are in, and how many more are in them.
    groups: Vec<G::Node>,
    inner: usize,
    /// Their errors, unless the list was cut short before their end.
    errors: Option<Vec<Diagnostic<G::Token>>>,
}
/// Emits lossless leaves from consecutive input slices. Groups hide balanced
/// storage blocks. A single items vector serves every level of the grammar.
pub struct Builder<'a, G: Grammar> {
    text: &'a [u16],
    /// The text up to the next hole.
    src: &'a [u16],
    pos: usize,
    /// The width of the holes before it.
    filled: usize,
    holes: &'a [Hole<'a, G>],
    pack: Pack<'a>,
    packed: Vec<Runs>,
    items: Vec<Green<G>>,
    /// Runs of old items, how many groups each is in, and which item it comes
    /// before.
    runs: Vec<(usize, usize, Seq<Green<G>>)>,
    /// The open groups, and which item each starts at.
    groups: Vec<(usize, G::Node)>,
    depth: usize,
    diagnostics: Vec<Diagnostic<G::Token>>,
    stalled: usize,
}
impl<'a, G: Grammar> Builder<'a, G> {
    fn new(text: &'a [u16], holes: &'a [Hole<'a, G>]) -> Self {
        let src = &text[..holes.first().map_or(text.len(), |h| h.at)];
        Self {
            text,
            src,
            pos: 0,
            filled: 0,
            holes,
            pack: Pack::new(src),
            packed: Vec::new(),
            items: Vec::new(),
            runs: Vec::new(),
            groups: Vec::new(),
            depth: 0,
            diagnostics: Vec::new(),
            stalled: 0,
        }
    }
    /// Call this wherever [`Grammar::item`] may be true of the next item. If it
    /// returns true, it has added one or more items, and the last one has just
    /// ended.
    #[inline]
    pub fn reuse(&mut self) -> bool {
        self.pos == self.src.len() && self.fill()
    }
    #[cold]
    fn fill(&mut self) -> bool {
        let Some((h, rest)) = self.holes.split_first() else {
            return false;
        };
        // Without errors, only the kind of the list matters, and how deep it is.
        let fits = self.groups().eq(h.groups.iter().copied())
            || h.errors.as_ref().is_some_and(Vec::is_empty)
                && (self.groups().next_back())
                    .zip(h.groups.last().copied())
                    .is_some_and(|(now, before)| G::alike(now, before))
                && self.groups.len() + h.inner <= G::DEPTH;
        if !fits {
            return false;
        }
        let start = self.position();
        match &h.errors {
            Some(errors) => {
                let moved = errors.iter().map(|d| Diagnostic {
                    kind: d.kind,
                    range: d.range.start + start..d.range.end + start,
                });
                self.diagnostics.extend(moved);
                self.diagnostics.truncate(MAX_DIAGNOSTICS)
            }
            None => {
                list_errors(&h.run, start, &mut self.diagnostics);
            }
        }
        self.depth = self.depth.max(self.groups.len() + h.inner);
        let run = (self.groups.len(), self.items.len(), h.run.clone());
        self.runs.push(run);
        self.filled += h.old.len();
        self.holes = rest;
        let end = rest.first().map_or(self.text.len(), |h| h.at);
        let pack = Pack::new(&self.text[self.pos..end]);
        self.src = &self.text[..end];
        self.packed
            .push(std::mem::replace(&mut self.pack, pack).finish());
        self.stalled = 0;
        true
    }
    /// The unit that follows [`Self::remaining`], or none at the end of the
    /// document. The text stops early where [`Self::reuse`] can go on.
    pub fn after(&self) -> Option<u16> {
        let h = self.holes.first()?;
        let mut unit = None;
        let start = h.parent.child(h.items.start)?.1;
        start.stream_range(0..1, &mut |s| unit = Some(s[0]));
        unit
    }
    /// The kinds of the open groups, outermost first.
    pub fn groups(&self) -> impl DoubleEndedIterator<Item = G::Node> + Clone {
        self.groups.iter().map(|g| g.1)
    }
    pub fn position(&self) -> usize {
        self.pos + self.filled
    }
    pub fn remaining(&self) -> &'a [u16] {
        &self.src[self.pos..]
    }
    pub fn peek(&self) -> Option<u16> {
        self.remaining().first().copied()
    }
    pub fn token(&mut self, k: G::Token, n: usize) {
        assert!(n > 0 && n <= self.remaining().len(), "invalid token width");
        self.items.push(Green::token(k, self.pack.take(n)));
        self.pos += n;
        self.stalled = 0
    }
    /// Width zero inserts an expected token without altering the source.
    /// More than 1024 of them in a row stop the parse with a panic.
    pub fn issue(&mut self, k: G::Token, width: usize) {
        assert!(width <= self.remaining().len());
        if width == 0 {
            crate::language::stalled(&mut self.stalled)
        } else {
            self.stalled = 0
        }
        // Keep all error leaves but bound the separate UI diagnostic list.
        if self.diagnostics.len() < MAX_DIAGNOSTICS {
            self.diagnostics.push(Diagnostic {
                kind: k,
                range: self.position()..self.position() + width,
            });
        }
        self.items.push(Green::token(k, self.pack.take(width)));
        self.pos += width;
    }
    // Opening is measurably slower unless this and `finish` are inlined.
    #[inline(always)]
    pub fn start(&mut self, n: G::Node) {
        self.groups.push((self.items.len(), n));
        self.depth = self.depth.max(self.groups.len())
    }
    #[inline(always)]
    pub fn finish(&mut self) {
        let (start, n) = self.groups.pop().expect("unbalanced grammar builder");
        if self.runs.last().is_some_and(|r| r.0 > self.groups.len()) {
            return self.finish_runs(start, n);
        }
        let group = Green(Data::Group(n, sequence::drain_tail(&mut self.items, start)));
        self.items.push(group);
    }
    /// The same for a group that has runs of old items in it.
    #[cold]
    fn finish_runs(&mut self, start: usize, n: G::Node) {
        let mut all = None;
        while let Some((_, i, run)) = self.runs.pop_if(|r| r.0 > self.groups.len()) {
            let after = sequence::bulk(&self.items[i..]);
            self.items.truncate(i);
            all = sequence::join(run, sequence::join(after, all))
        }
        all = sequence::join(sequence::bulk(&self.items[start..]), all);
        self.items.truncate(start);
        self.items.push(Green(Data::Group(n, all)))
    }
    fn complete(&self) -> bool {
        self.holes.is_empty()
            && self.pos == self.text.len()
            && self.items.len() == 1
            && self.groups.is_empty()
    }
    fn parsed(mut self) -> Parsed<G> {
        self.packed.push(self.pack.finish());
        Parsed {
            texts: self.packed,
            tree: self.items.pop().unwrap(),
            depth: self.depth,
            diagnostics: self.diagnostics,
        }
    }
}
struct Parsed<G: Grammar> {
    /// The text before each hole, and after the last.
    texts: Vec<Runs>,
    tree: Green<G>,
    depth: usize,
    diagnostics: Vec<Diagnostic<G::Token>>,
}
/// Parse a whole document. If that fails, tell where, and how many holes were
/// filled.
fn parse<'a, G: Grammar>(
    g: G,
    s: &'a [u16],
    holes: &'a [Hole<'a, G>],
    work: &mut Work,
) -> Result<Parsed<G>, (usize, usize)> {
    let mut b = Builder::new(s, holes);
    let strict = g.parse(g.root(), &mut b);
    if strict.is_ok() && b.complete() {
        return Ok(b.parsed());
    }
    let error = strict.err().unwrap_or(b.position());
    let mut b = Builder::new(s, holes);
    if g.recover(&mut b) && b.complete() && !b.diagnostics.is_empty() {
        work.recovered = true;
        return Ok(b.parsed());
    }
    Err((error, holes.len() - b.holes.len()))
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Subtree,
    Siblings,
    Full,
}
#[derive(Clone, Debug)]
pub struct Work {
    pub mode: Mode,
    /// Interval parsed again in the old snapshot. Further out, only the ends of
    /// the groups around it are.
    pub old: Range<usize>,
    /// Interval produced in the new snapshot.
    pub new: Range<usize>,
    /// All that was parsed again in the new snapshot, in order. Every token
    /// outside these ranges is as before. One is empty where only missing syntax
    /// can have changed.
    pub changed: Vec<Range<usize>>,
    /// Sum of fragment input lengths, including unsuccessful attempts.
    pub submitted: usize,
    pub attempts: usize,
    pub recovered: bool,
    pub ancestors: usize,
}
#[derive(Clone)]
pub struct Document<G: Grammar> {
    runs: Runs,
    grammar: G,
    green: Green<G>,
    /// At least as many groups as any token is in.
    depth: usize,
    diagnostics: Vec<Diagnostic<G::Token>>,
    work: Work,
}
#[derive(Clone)]
pub struct Red<'a, G: Grammar> {
    doc: &'a Document<G>,
    green: &'a Green<G>,
    start: usize,
    index: usize,
    parent: Option<Arc<Self>>,
}
impl<'a, G: Grammar> Red<'a, G> {
    pub fn green(&self) -> &'a Green<G> {
        self.green
    }
    pub fn parent(&self) -> Option<&Self> {
        self.parent.as_deref()
    }
    pub fn index(&self) -> usize {
        self.index
    }
    pub fn range(&self) -> Range<usize> {
        self.start..self.start + self.green.width()
    }
    pub fn child(&self, i: usize) -> Option<Self> {
        let (p, g) = self.green.child(i)?;
        Some(Self {
            doc: self.doc,
            green: g,
            start: self.start + p,
            index: i,
            parent: Some(Arc::new(self.clone())),
        })
    }
    pub fn token_at(&self, pos: usize) -> Option<Self> {
        if !self.range().contains(&pos) {
            return None;
        }
        let mut n = self.clone();
        while n.green.text().is_none() {
            n = n.child(n.green.covering(pos - n.start)?)?
        }
        Some(n)
    }
}
struct Frame<'a, G: Grammar> {
    g: &'a Green<G>,
    start: usize,
    index: usize,
}

/// List the errors in a run of items, until the list is full.
fn list_errors<G: Grammar>(
    s: &Seq<Green<G>>,
    mut start: usize,
    out: &mut Vec<Diagnostic<G::Token>>,
) -> bool {
    out.len() < MAX_DIAGNOSTICS
        && sequence::visit(s, &mut |g: &Green<G>| {
            let end = start + g.width();
            let more = match &g.0 {
                Data::Group(_, s) => list_errors(s, start, out),
                Data::Token(k, ..) if k.is_error() => {
                    out.push(Diagnostic {
                        kind: *k,
                        range: start..end,
                    });
                    out.len() < MAX_DIAGNOSTICS
                }
                Data::Token(..) => true,
            };
            start = end;
            more
        })
}
impl<G: Grammar> Document<G> {
    pub fn new(grammar: G, src: &[u16]) -> Self {
        let work = Work {
            mode: Mode::Full,
            old: 0..0,
            new: 0..src.len(),
            changed: Vec::new(),
            submitted: src.len(),
            attempts: 1,
            ancestors: 0,
            recovered: false,
        };
        Self::full(grammar, src, work)
    }
    fn full(grammar: G, src: &[u16], mut work: Work) -> Self {
        work.changed = vec![0..src.len()];
        match parse(grammar, src, &[], &mut work) {
            Ok(mut parsed) => Self {
                runs: parsed.texts.pop().unwrap(),
                grammar,
                green: parsed.tree,
                depth: parsed.depth,
                work,
                diagnostics: parsed.diagnostics,
            },
            Err((p, _)) => {
                let (n, k) = grammar.error_kinds();
                let mut pack = Pack::new(src);
                let green = if src.is_empty() {
                    Green::group(n, &[])
                } else {
                    Green::group(n, &[Green::token(k, pack.take(src.len()))])
                };
                Self {
                    runs: pack.finish(),
                    grammar,
                    green,
                    depth: 1,
                    work,
                    diagnostics: vec![Diagnostic {
                        kind: k,
                        range: p..p,
                    }],
                }
            }
        }
    }
    pub fn visit_text(&self, r: Range<usize>, f: &mut dyn FnMut(&[u16])) -> Option<()> {
        self.runs.visit(r, f)
    }
    pub fn green(&self) -> &Green<G> {
        &self.green
    }
    pub fn width(&self) -> usize {
        self.green.width()
    }
    pub fn error(&self) -> Option<usize> {
        self.diagnostics.first().map(|d| d.range.start)
    }
    pub fn diagnostics(&self) -> &[Diagnostic<G::Token>] {
        &self.diagnostics
    }
    /// The part of [`Self::diagnostics`] that overlaps a range, and the missing
    /// syntax in it or at either end. That list is cut short after 128 errors,
    /// so a later range can miss some. [`Self::visit_tokens`] finds them all.
    pub fn diagnostics_in(&self, range: Range<usize>) -> Option<Vec<Diagnostic<G::Token>>> {
        if range.start > range.end || range.end > self.width() {
            return None;
        }
        let listed = self.diagnostics.iter();
        Some(
            listed
                .filter(|d| within(&d.range, &range))
                .cloned()
                .collect(),
        )
    }
    /// The tokens that overlap a range, in source order, and the missing syntax
    /// in it or at either end. Only the groups that touch the range are read.
    pub fn visit_tokens(
        &self,
        range: Range<usize>,
        f: &mut dyn FnMut(G::Token, Range<usize>),
    ) -> Option<()> {
        if range.start > range.end || range.end > self.width() {
            return None;
        }
        self.green.visit_tokens(0, &range, f);
        Some(())
    }
    /// Every element that overlaps a range or touches it, with its range and
    /// depth, parents first.
    pub fn visit_tree(
        &self,
        range: Range<usize>,
        f: &mut dyn FnMut(ElementKind<G>, Range<usize>, usize),
    ) -> Option<()> {
        if range.start > range.end || range.end > self.width() {
            return None;
        }
        self.green.visit(0, 0, &range, f);
        Some(())
    }
    pub fn work(&self) -> &Work {
        &self.work
    }
    pub fn red(&self) -> Red<'_, G> {
        Red {
            doc: self,
            green: &self.green,
            start: 0,
            index: 0,
            parent: None,
        }
    }
    pub fn replace(&self, n: &Red<'_, G>, s: &[u16]) -> Option<Self> {
        if !std::ptr::eq(n.doc, self) {
            return None;
        }
        self.edit(n.range(), s)
    }
    /// The errors in a run of items, from where it starts. None if the list
    /// stops before its end.
    fn errors_in(&self, run: &Seq<Green<G>>, r: Range<usize>) -> Option<Vec<Diagnostic<G::Token>>> {
        if let Some(last) = self.diagnostics.get(MAX_DIAGNOSTICS - 1)
            && last.range.start <= r.end
        {
            return None;
        }
        // Missing syntax right before or after the run isn't part of it, so the
        // tree tells which there is part of it.
        let missing = |at: usize, errors: &mut Vec<_>| {
            sequence::visit_touching(run, 0, &(at..at), &mut |g, start| {
                g.visit_tokens(start, &(at..at), &mut |kind, range| {
                    if kind.is_error() && range == (at..at) {
                        errors.push(Diagnostic { kind, range })
                    }
                })
            })
        };
        let first = self
            .diagnostics
            .partition_point(|d| d.range.start < r.start || d.range == (r.start..r.start));
        let mut errors = Vec::new();
        missing(0, &mut errors);
        let listed = self.diagnostics[first..].iter();
        errors.extend(
            listed
                .take_while(|d| d.range.start < r.end)
                .map(|d| Diagnostic {
                    kind: d.kind,
                    range: d.range.start - r.start..d.range.end - r.start,
                }),
        );
        missing(r.len(), &mut errors);
        Some(errors)
    }
    pub fn edit(&self, range: Range<usize>, insert: &[u16]) -> Option<Self> {
        if range.start > range.end || range.end > self.width() {
            return None;
        }
        let size = (self.width() - range.len()).checked_add(insert.len())?;
        let mut work = Work {
            mode: Mode::Full,
            old: 0..self.width(),
            new: 0..size,
            changed: Vec::new(),
            submitted: 0,
            attempts: 0,
            ancestors: 0,
            recovered: false,
        };
        let mut path = vec![Frame {
            g: &self.green,
            start: 0,
            index: 0,
        }];
        let lang = self.grammar;
        // Descend only while the edit fits wholly in one child.
        loop {
            let f = path.last().unwrap();
            let local = range.start - f.start;
            let probe = if range.is_empty() {
                local.saturating_sub(1)
            } else {
                local
            };
            let Some(i) = f.g.covering(probe) else { break };
            let (offset, c) = f.g.child(i)?;
            let start = f.start + offset;
            if range.end > start + c.width() {
                break;
            }
            path.push(Frame {
                g: c,
                start,
                index: i,
            })
        }
        if let Some(next) = self.restart(&path, &range, insert, &mut work) {
            return Some(next);
        }
        // Looking for holes, and attempts that fail, must cost little next to the
        // full parse that may follow.
        let mut looks = (size / 64).max(1024);
        let mut holes = Vec::new();
        self.holes(
            &self.green,
            0,
            &range,
            &mut Vec::new(),
            &mut looks,
            &mut holes,
        );
        let limit = (size / 16).max(512);
        let mut buf = Vec::new();
        loop {
            // What was inserted is parsed anyway, but twice if an attempt fails. That
            // is only worth it for an insertion shorter than what is left out.
            let filled: usize = holes.iter().map(|h| h.old.len()).sum();
            let around = size - filled - insert.len();
            if work.submitted + around > limit || insert.len() > filled || looks == 0 {
                holes.clear()
            }
            buf.clear();
            let mut from = 0;
            for h in &mut holes {
                self.copy(from..h.old.start, &range, insert, &mut buf);
                h.at = buf.len();
                from = h.old.end
            }
            self.copy(from..self.width(), &range, insert, &mut buf);
            work.attempts += 1;
            work.submitted = work.submitted.saturating_add(buf.len());
            if holes.is_empty() {
                return Some(Self::full(lang, &buf, work));
            }
            match parse(lang, &buf, &holes, &mut work) {
                Ok(parsed) => {
                    let mut runs = self.runs.clone();
                    let mut end = self.width();
                    let mut past = size;
                    for (i, text) in parsed.texts.into_iter().enumerate().rev() {
                        let hole = holes[..i].last();
                        let start = hole.map_or(0, |h| h.old.end);
                        let from = past - text.len();
                        work.changed.push(from..past);
                        past = from - hole.map_or(0, |h| h.old.len());
                        runs = runs.splice(start..end, text);
                        if start <= range.start && range.end <= end {
                            work.old = start..end
                        }
                        end = hole.map_or(0, |h| h.old.start)
                    }
                    work.changed.reverse();
                    work.new = work.old.start..work.old.end - range.len() + insert.len();
                    work.mode = Mode::Siblings;
                    work.ancestors = path.len() - 1;
                    assert_eq!(parsed.tree.width(), size);
                    return Some(Self {
                        runs,
                        grammar: lang,
                        green: parsed.tree,
                        depth: parsed.depth,
                        diagnostics: parsed.diagnostics,
                        work,
                    });
                }
                Err((_, filled)) => {
                    // The text went on into the first hole that wasn't filled.
                    // Take in about as much again of what is there.
                    if filled == holes.len() {
                        holes.clear();
                        continue;
                    }
                    let h = holes.remove(filled);
                    let mut parts = Vec::new();
                    let mut items = h.items.clone();
                    let mut at = h.old.start;
                    let mut more = at + buf.len();
                    while !items.is_empty()
                        && at < more + limit
                        && (at < more || !self.item(h.parent, items.start, &mut looks))
                    {
                        let child = h.parent.child(items.start)?.1;
                        // The items in a long one may still fit, so less is parsed.
                        if child.width() > 512 {
                            let groups = &mut h.groups.clone();
                            let known = parts.len();
                            self.holes(child, at, &range, groups, &mut looks, &mut parts);
                            // This count has to be exact. If the loop then stops
                            // between two items, the limit is passed.
                            more += parts[known..].iter().map(|h| h.old.len()).sum::<usize>()
                        }
                        at += child.width();
                        items.start += 1
                    }
                    if !items.is_empty() {
                        let hole = |items| self.hole(h.parent, h.start, items, &h.groups);
                        let rest = hole(items);
                        // The items before an error can move without it.
                        if let Some((clean, others)) = self.split(&rest, &mut looks) {
                            parts.extend([hole(clean), hole(others)])
                        } else {
                            parts.push(rest)
                        }
                    }
                    holes.splice(filled..filled, parts);
                }
            }
        }
    }
    fn hole<'a>(
        &self,
        parent: &'a Green<G>,
        start: usize,
        items: Range<usize>,
        groups: &[G::Node],
    ) -> Hole<'a, G> {
        let at = |i| start + parent.boundary(i).unwrap();
        let old = at(items.start)..at(items.end);
        let run = parent.run(items.clone());
        Hole {
            at: 0,
            parent,
            start,
            items,
            errors: self.errors_in(&run, old.clone()),
            run,
            old,
            groups: groups.to_vec(),
            inner: self.depth - groups.len(),
        }
    }
    /// The items before the first one with an error, and the others.
    fn split(&self, h: &Hole<'_, G>, looks: &mut usize) -> Option<(Range<usize>, Range<usize>)> {
        let error = h.old.start + h.errors.as_ref()?.first()?.range.start;
        let error = h.parent.covering((error - h.start).checked_sub(1)?)?;
        let mut item = |i: &usize| self.item(h.parent, *i, looks);
        let last = (h.items.start..error).rev().find(&mut item)?;
        let next = (last + 1..h.items.end).find(&mut item)?;
        Some((h.items.start..last + 1, next..h.items.end))
    }
    /// Copy a part of the old text, with the edit made if it is in there.
    fn copy(&self, r: Range<usize>, edit: &Range<usize>, insert: &[u16], out: &mut Vec<u16>) {
        let mut copy = |r| {
            self.visit_text(r, &mut |s| out.extend_from_slice(s))
                .unwrap()
        };
        if r.start <= edit.start && edit.end <= r.end {
            copy(r.start..edit.start);
            out.extend_from_slice(insert);
            self.visit_text(edit.end..r.end, &mut |s| out.extend_from_slice(s))
                .unwrap()
        } else {
            copy(r)
        }
    }
    /// Most edits only change one token.
    fn restart(
        &self,
        path: &[Frame<'_, G>],
        range: &Range<usize>,
        insert: &[u16],
        work: &mut Work,
    ) -> Option<Self> {
        let [.., parent, f] = path else { return None };
        f.g.text()?;
        let entry = self.grammar.restart(parent.g, f.index)?;
        let old = f.start..f.start + f.g.width();
        // It can run into an error next to it.
        let first = self
            .diagnostics
            .partition_point(|d| d.range.end < old.start);
        if first == MAX_DIAGNOSTICS
            || self.diagnostics[first..]
                .first()
                .is_some_and(|d| d.range.start <= old.end)
        {
            return None;
        }
        let mut buf = Vec::with_capacity(old.len() - range.len() + insert.len());
        self.copy(old.clone(), range, insert, &mut buf);
        work.attempts += 1;
        work.submitted += buf.len();
        let mut b = Builder::new(&buf, &[]);
        if self.grammar.parse(entry, &mut b).is_err() || !b.complete() {
            return None;
        }
        let mut parsed = b.parsed();
        let mut green = parsed.tree;
        for (f, child) in path.iter().zip(&path[1..]).rev() {
            green = f.g.replace_child(child.index, green)
        }
        let mut diagnostics = self.diagnostics.clone();
        for d in &mut diagnostics[first..] {
            d.range.start = d.range.start - range.len() + insert.len();
            d.range.end = d.range.end - range.len() + insert.len()
        }
        Some(Self {
            runs: self.runs.splice(old.clone(), parsed.texts.pop().unwrap()),
            grammar: self.grammar,
            green,
            depth: self.depth,
            diagnostics,
            work: Work {
                mode: Mode::Subtree,
                new: old.start..old.start + buf.len(),
                changed: vec![old.start..old.start + buf.len()],
                old,
                ancestors: path.len() - 1,
                ..work.clone()
            },
        })
    }
    /// Whether a child is an item. Once there are no looks left, all of them are,
    /// so that searches stop. What they found is then not used.
    fn item(&self, g: &Green<G>, i: usize, looks: &mut usize) -> bool {
        *looks = looks.saturating_sub(1);
        *looks == 0 || self.grammar.item(g, i)
    }
    /// Find the items on either side of an edit. The rest of the text is parsed,
    /// so the groups in it are searched too.
    fn holes<'a>(
        &self,
        g: &'a Green<G>,
        at: usize,
        edit: &Range<usize>,
        groups: &mut Vec<G::Node>,
        looks: &mut usize,
        out: &mut Vec<Hole<'a, G>>,
    ) {
        let Kind::Node(kind) = g.kind() else { return };
        // A small group is faster to parse.
        if g.width() < 64 {
            return;
        }
        groups.push(kind);
        let count = g.child_count();
        let mut item = |i: &usize| self.item(g, *i, looks);
        let start = |i: usize| at + g.boundary(i).unwrap();
        // At least one unit has to stand between an item and the edit.
        let before = match edit.start.checked_sub(at + 1) {
            Some(p) => g.covering(p).unwrap_or(count),
            None => 0,
        };
        let after = match edit.end.checked_sub(at) {
            Some(p) => g.covering(p).map_or(count, |i| i + 1),
            None => 0,
        };
        let mut last = (0..before).rev().find(&mut item);
        if let Some(i) = last
            && (i + 1..count)
                .find(&mut item)
                .is_none_or(|i| start(i) >= edit.start)
            && self
                .errors_in(&g.run(i..i + 1), start(i)..start(i + 1))
                .is_none_or(|e| !e.is_empty())
        {
            // Its errors may depend on how the next item starts.
            last = (0..i).rev().find(&mut item)
        }
        let first = last.and_then(|last| (0..=last).find(&mut item));
        let left = first.zip(last);
        let first = (after..count).find(&mut item);
        let right = first.and_then(|i| Some((i, (i..count).rev().find(&mut item)?)));
        let mut runs = [left, right].into_iter().flatten().peekable();
        let mut i = 0;
        while i < count && *looks > 0 {
            *looks -= 1;
            let Some((first, last)) = runs.next_if(|r| r.0 == i) else {
                let child = g.child(i).unwrap().1;
                self.holes(child, start(i), edit, groups, looks, out);
                i += 1;
                continue;
            };
            i = last + 1;
            out.push(self.hole(g, at, first..i, groups))
        }
        groups.pop();
    }
}

impl<G: Grammar> Green<G> {
    /// Stream a UTF-16 range from a subtree. Use Document::visit_text for fast sequential reads.
    pub fn visit_text(&self, r: Range<usize>, f: &mut dyn FnMut(&[u16])) -> Option<()> {
        if r.start > r.end || r.end > self.width() {
            return None;
        }
        if !r.is_empty() {
            self.stream_range(r, f)
        }
        Some(())
    }
    /// Copy fully covered groups in a single traversal, without computing
    /// a clipped range for each descendant.
    pub fn append_range(&self, r: Range<usize>, out: &mut Vec<u16>) -> Option<()> {
        if r.start > r.end || r.end > self.width() {
            return None;
        }
        if r.is_empty() {
            return Some(());
        }
        if r.len() == self.width() {
            self.append(out)
        } else if let Data::Group(_, s) = &self.0 {
            sequence::visit_range(s, r, &mut |child, part| {
                if part.len() == child.width() {
                    child.append(out)
                } else {
                    child.append_range(part, out).unwrap()
                }
            })
        } else {
            out.extend_from_slice(&self.text().unwrap()[r])
        }
        Some(())
    }
    fn visit_tokens(
        &self,
        start: usize,
        range: &Range<usize>,
        f: &mut dyn FnMut(G::Token, Range<usize>),
    ) {
        match &self.0 {
            Data::Group(_, s) => sequence::visit_touching(s, start, range, &mut |child, at| {
                child.visit_tokens(at, range, f)
            }),
            Data::Token(kind, ..) => {
                let at = start..start + self.width();
                if within(&at, range) {
                    f(*kind, at)
                }
            }
        }
    }
    fn stream_range(&self, r: Range<usize>, f: &mut dyn FnMut(&[u16])) {
        match &self.0 {
            Data::Group(_, s) => {
                sequence::visit_range(s, r, &mut |child, part| child.stream_range(part, f))
            }
            _ => f(&self.text().unwrap()[r]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sequence::LOOKED;

    // Rows of one group per ten units, with a token for each unit.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Rows;
    impl TokenKind for Rows {
        const ALL: &'static [Self] = &[Rows];
        fn id(self) -> u16 {
            0
        }
    }
    impl Grammar for Rows {
        type Token = Rows;
        type Node = ();
        type Entry = ();
        const DEPTH: usize = usize::MAX;
        fn root(self) {}
        fn parse(self, _: (), b: &mut Builder<'_, Self>) -> Result<(), usize> {
            b.start(());
            while !b.remaining().is_empty() {
                b.start(());
                (0..10).for_each(|_| b.token(Rows, 1));
                b.finish()
            }
            b.finish();
            Ok(())
        }
        fn error_kinds(self) -> ((), Rows) {
            ((), Rows)
        }
    }
    #[test]
    fn a_range_reads_only_the_groups_it_touches() {
        let d = Document::new(Rows, &[120; 100_000]);
        let looked = |range: Range<usize>, tokens: usize| {
            let mut found = 0;
            LOOKED.set(0);
            d.visit_tokens(range, &mut |_, _| found += 1).unwrap();
            assert_eq!(found, tokens);
            LOOKED.get()
        };
        assert!(looked(50_000..50_040, 40) < 250);
        assert!(looked(100_000..100_000, 0) < 250);
        assert!(looked(0..100_000, 100_000) > 100_000);
    }
}
