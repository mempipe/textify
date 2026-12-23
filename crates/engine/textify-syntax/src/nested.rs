//! Grammar-directed recursive syntax. All positions are UTF-16 code units.
//! Physical lines have no role in node boundaries or invalidation.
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

/// Fragment rules must be self-contained. A successful fragment must produce
/// exactly what a full parse would put in this slot, with unchanged neighbours.
/// Grammars with context-sensitive boundaries should decline unsafe candidates.
///
/// This holds in a document with errors elsewhere too. They are kept until a
/// fragment takes them in. So text must be read from left to right. How a
/// window is read may depend on its own text, the groups it is in and the one
/// unit that follows, and on nothing else.
pub trait Grammar: Copy {
    type Token: TokenKind;
    type Node: Copy + Eq + Debug;
    type Entry: Copy;
    fn root(self) -> Self::Entry;
    /// Parse the entire selected input or return the first error offset.
    fn parse(
        self,
        entry: Self::Entry,
        depth: usize,
        b: &mut Builder<'_, Self>,
    ) -> Result<(), usize>;
    /// Optional recovery after strict parsing fails. A fragment may recover
    /// only when its boundaries remain safe. Emit at least one issue on success.
    fn recover(self, _entry: Self::Entry, _depth: usize, _b: &mut Builder<'_, Self>) -> bool {
        false
    }
    /// Lossless fallback for a malformed root.
    fn error_kinds(self) -> (Self::Node, Self::Token);
    /// Safe entry point for a single child in the current parent.
    fn restart(self, _parent: &Green<Self>, _index: usize) -> Option<Self::Entry> {
        None
    }
    /// Optional sibling splice. The fragment must wrap the new children in
    /// one temporary group. The selected children include all affected trivia.
    fn window(self, _parent: &Green<Self>, _edit: Range<usize>) -> Option<Window<Self::Entry>> {
        None
    }
    fn child_depth(self, _parent: Self::Node, depth: usize) -> usize {
        depth + 1
    }
}

pub struct Window<E> {
    pub children: Range<usize>,
    pub entry: E,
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
            Data::Group(_, s) => sequence::visit(s, &mut |child| child.append(out)),
            _ => out.extend_from_slice(self.text().unwrap()),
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
    fn splice(&self, r: Range<usize>, fragment: Self) -> Option<Self> {
        let (Data::Group(n, seq), Data::Group(_, items)) = (&self.0, fragment.0) else {
            return None;
        };
        let (l, rest) = sequence::split(seq.clone(), r.start);
        let (_, right) = sequence::split(rest, r.len());
        Some(Self(Data::Group(
            *n,
            sequence::join(sequence::join(l, items), right),
        )))
    }
}

/// An open document lists its first problems only.
const MAX_DIAGNOSTICS: usize = 128;
/// Emits lossless leaves from consecutive input slices. Groups hide balanced
/// storage blocks. A single items vector serves every level of the grammar.
pub struct Builder<'a, G: Grammar> {
    src: &'a [u16],
    pack: Pack<'a>,
    pos: usize,
    items: Vec<Green<G>>,
    marks: Vec<usize>,
    diagnostics: Vec<Diagnostic<G::Token>>,
    stalled: usize,
}
impl<'a, G: Grammar> Builder<'a, G> {
    pub fn position(&self) -> usize {
        self.pos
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
                range: self.pos..self.pos + width,
            });
        }
        self.items.push(Green::token(k, self.pack.take(width)));
        self.pos += width;
    }
    pub fn start(&mut self) {
        self.marks.push(self.items.len())
    }
    pub fn finish(&mut self, n: G::Node) {
        let i = self.marks.pop().expect("unbalanced grammar builder");
        let group = Green(Data::Group(n, sequence::drain_tail(&mut self.items, i)));
        self.items.push(group);
    }
}
struct Parsed<G: Grammar> {
    runs: Runs,
    tree: Green<G>,
    diagnostics: Vec<Diagnostic<G::Token>>,
}
fn parse<G: Grammar>(
    g: G,
    e: G::Entry,
    depth: usize,
    s: &[u16],
    work: &mut Work,
) -> Result<Parsed<G>, usize> {
    let mut b = Builder {
        src: s,
        pack: Pack::new(s),
        pos: 0,
        items: Vec::new(),
        marks: Vec::new(),
        diagnostics: Vec::new(),
        stalled: 0,
    };
    let strict = g.parse(e, depth, &mut b);
    if strict.is_err() || b.pos != s.len() || b.items.len() != 1 || !b.marks.is_empty() {
        let error = strict.err().unwrap_or(b.pos);
        b.pos = 0;
        b.pack = Pack::new(s);
        b.items.clear();
        b.marks.clear();
        b.diagnostics.clear();
        b.stalled = 0;
        if !g.recover(e, depth, &mut b)
            || b.pos != s.len()
            || b.items.len() != 1
            || !b.marks.is_empty()
            || b.diagnostics.is_empty()
        {
            return Err(error);
        }
        work.recovered = true;
    }
    Ok(Parsed {
        runs: b.pack.finish(),
        tree: b.items.pop().unwrap(),
        diagnostics: b.diagnostics,
    })
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Unchanged,
    Subtree,
    Siblings,
    Full,
}
#[derive(Clone, Debug)]
pub struct Work {
    pub mode: Mode,
    /// Interval replaced in the old snapshot.
    pub old: Range<usize>,
    /// Interval produced in the new snapshot.
    pub new: Range<usize>,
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
    depth: usize,
    index: usize,
}

/// Errors with no width. Only these leaves are empty.
fn missing<G: Grammar>(g: &Green<G>) -> usize {
    match g.kind() {
        Kind::Token(_) => usize::from(g.width() == 0),
        Kind::Node(_) => (0..g.child_count())
            .map(|i| missing(g.child(i).unwrap().1))
            .sum(),
    }
}
impl<G: Grammar> Document<G> {
    pub fn new(grammar: G, src: &[u16]) -> Self {
        let work = Work {
            mode: Mode::Full,
            old: 0..0,
            new: 0..src.len(),
            submitted: src.len(),
            attempts: 1,
            ancestors: 0,
            recovered: false,
        };
        Self::full(grammar, src, work)
    }
    fn full(grammar: G, src: &[u16], mut work: Work) -> Self {
        match parse(grammar, grammar.root(), 0, src, &mut work) {
            Ok(parsed) => Self {
                runs: parsed.runs,
                grammar,
                green: parsed.tree,
                work,
                diagnostics: parsed.diagnostics,
            },
            Err(p) => {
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
    pub fn edit(&self, range: Range<usize>, insert: &[u16]) -> Option<Self> {
        if range.start > range.end || range.end > self.width() {
            return None;
        }
        let size = (self.width() - range.len()).checked_add(insert.len())?;
        let mut work = Work {
            mode: Mode::Full,
            old: 0..self.width(),
            new: 0..size,
            submitted: 0,
            attempts: 0,
            ancestors: 0,
            recovered: false,
        };
        if range.len() == insert.len() {
            let mut rest = Some(insert);
            self.visit_text(range.clone(), &mut |text| {
                rest = rest.and_then(|r| r.strip_prefix(text))
            })?;
            if rest.is_some() {
                work.mode = Mode::Unchanged;
                work.old = range.clone();
                work.new = range;
                return Some(Self {
                    work,
                    ..self.clone()
                });
            }
        }
        let mut path = vec![Frame {
            g: &self.green,
            start: 0,
            depth: 0,
            index: 0,
        }];
        let lang = self.grammar;
        // A full list may be cut short. Only a full parse finds the rest.
        let full_only = self.diagnostics.len() == MAX_DIAGNOSTICS;
        if !full_only {
            // Descend only while the edit fits wholly in one child.
            loop {
                let f = path.last().unwrap();
                let Kind::Node(n) = f.g.kind() else { break };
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
                    depth: lang.child_depth(n, f.depth),
                    index: i,
                })
            }
        }
        let mut buf = Vec::new();
        for j in (0..path.len()).rev() {
            let f = &path[j];
            let local = range.start - f.start..range.end - f.start;
            // A sibling window is tried before reparsing an entire group.
            let window = if !full_only {
                lang.window(f.g, local.clone())
            } else {
                None
            };
            let slot = if j == 0 {
                Some(lang.root())
            } else if j == 1 && f.g.width() == self.width() {
                None
            } else {
                lang.restart(path[j - 1].g, f.index)
            };
            for (entry, children) in [
                window.map(|w| (w.entry, Some(w.children))),
                slot.map(|e| (e, None)),
            ]
            .into_iter()
            .flatten()
            {
                let root = j == 0 && children.is_none();
                let mut text = 0..f.g.width();
                let mut depth = f.depth;
                if let Some(r) = &children {
                    let Kind::Node(n) = f.g.kind() else { continue };
                    if r.start > r.end || r.end > f.g.child_count() {
                        continue;
                    }
                    text = f.g.boundary(r.start)?..f.g.boundary(r.end)?;
                    if text.start > local.start || text.end < local.end {
                        continue;
                    }
                    depth = lang.child_depth(n, depth);
                }
                // After a failure, start over once the failures so far or the
                // next fragment exceed half the document.
                let len = text.len() - range.len() + insert.len();
                if !root && work.attempts > 0 && work.submitted.max(len) > size / 2 {
                    continue;
                }
                let start = f.start + text.start;
                let old_end = f.start + text.end;
                let old = self.diagnostics.partition_point(|d| d.range.start < start)
                    ..self.diagnostics.partition_point(|d| d.range.end <= old_end);
                let before = |p: usize| self.diagnostics.partition_point(|d| d.range.end < p);
                let until = |p: usize| self.diagnostics.partition_point(|d| d.range.start <= p);
                if !root && before(start) < until(old_end) {
                    // A child can run into an error next to it. An error with
                    // no width at a window's edge can be a neighbour's. In
                    // both cases a wider fragment has to settle it.
                    let Some(r) = &children else { continue };
                    let listed = self.diagnostics[old.clone()].iter().map(|d| &d.range);
                    let listed = listed.filter(|r| r.is_empty());
                    let shared = listed.clone().any(|r| r.start == start || r.end == old_end);
                    let own = r.clone().map(|i| missing(f.g.child(i).unwrap().1));
                    if shared && own.sum::<usize>() != listed.count() {
                        continue;
                    }
                }
                buf.clear();
                f.g.append_range(text, &mut buf)?;
                let cut = range.start - start..range.end - start;
                buf.splice(cut, insert.iter().copied());
                work.attempts += 1;
                work.submitted = work.submitted.saturating_add(buf.len());
                if root {
                    return Some(Self::full(lang, &buf, work));
                }
                let Ok(parsed) = parse(lang, entry, depth, &buf, &mut work) else {
                    continue;
                };
                let fragment = parsed.tree;
                // Keep the errors on either side, and move the later ones.
                let moved = |d: &Diagnostic<G::Token>, from: usize, to: usize| Diagnostic {
                    kind: d.kind,
                    range: d.range.start - from + to..d.range.end - from + to,
                };
                let mut diagnostics = self.diagnostics[..old.start].to_vec();
                diagnostics.extend(parsed.diagnostics.iter().map(|d| moved(d, 0, start)));
                let after = &self.diagnostics[old.end..];
                diagnostics.extend(after.iter().map(|d| moved(d, range.len(), insert.len())));
                diagnostics.truncate(MAX_DIAGNOSTICS);
                let mut g = if let Some(r) = children {
                    work.mode = Mode::Siblings;
                    let Some(node) = f.g.splice(r, fragment) else {
                        continue;
                    };
                    node
                } else {
                    work.mode = Mode::Subtree;
                    fragment
                };
                for k in (1..=j).rev() {
                    g = path[k - 1].g.replace_child(path[k].index, g)
                }
                assert_eq!(g.width(), size);
                work.old = start..old_end;
                work.new = start..start + buf.len();
                work.ancestors = j;
                return Some(Self {
                    runs: self.runs.splice(work.old.clone(), parsed.runs),
                    grammar: lang,
                    green: g,
                    diagnostics,
                    work,
                });
            }
        }
        unreachable!("root parse is always available")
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
        fn root(self) {}
        fn parse(self, _: (), _: usize, b: &mut Builder<'_, Self>) -> Result<(), usize> {
            b.start();
            while !b.remaining().is_empty() {
                b.start();
                (0..10).for_each(|_| b.token(Rows, 1));
                b.finish(())
            }
            b.finish(());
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
