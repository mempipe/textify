//! Grammar-directed recursive syntax. All positions are UTF-16 code units.
//! Physical lines have no role in node boundaries or invalidation.
use crate::{
    TokenKind,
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
/// This holds in a document with errors elsewhere too. A recovered fragment is
/// kept while the text around it changes, until an edit touches it. So neither
/// the fragment nor its neighbours may depend on each other's text, except for
/// the one unit that follows.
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic<K> {
    pub kind: K,
    pub range: Range<usize>,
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
        self.pos += n
    }
    /// Width zero inserts an expected token without altering the source.
    pub fn issue(&mut self, k: G::Token, width: usize) {
        assert!(width <= self.remaining().len());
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
    };
    let strict = g.parse(e, depth, &mut b);
    if strict.is_err() || b.pos != s.len() || b.items.len() != 1 || !b.marks.is_empty() {
        let error = strict.err().unwrap_or(b.pos);
        b.pos = 0;
        b.pack = Pack::new(s);
        b.items.clear();
        b.marks.clear();
        b.diagnostics.clear();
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
    /// Sum of fragment input lengths, including unsuccessful attempts and the
    /// fragments parsed again to isolate errors.
    pub submitted: usize,
    pub attempts: usize,
    pub recovered: bool,
    pub ancestors: usize,
}
/// Text with errors that recovers the same way when it is parsed alone.
#[derive(Clone, Debug)]
struct Region {
    range: Range<usize>,
    /// How many of the document's diagnostics are in it.
    errors: usize,
}
#[derive(Clone)]
pub struct Document<G: Grammar> {
    runs: Runs,
    grammar: G,
    green: Green<G>,
    diagnostics: Vec<Diagnostic<G::Token>>,
    // Regions with errors, in order. They don't overlap, and an edit that
    // touches one reparses all of it. None if an error couldn't be isolated or
    // the diagnostics may be cut short. The next edit then starts over.
    regions: Option<Vec<Region>>,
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

/// Same shape over the same text. For assertions.
fn same_shape<G: Grammar>(a: &Green<G>, b: &Green<G>) -> bool {
    a.kind() == b.kind()
        && a.width() == b.width()
        && a.child_count() == b.child_count()
        && (0..a.child_count()).all(|i| same_shape(a.child(i).unwrap().1, b.child(i).unwrap().1))
}
/// Nodes from the root down to the smallest one that holds the range.
fn path_to<G: Grammar>(g: G, root: &Green<G>, range: Range<usize>) -> Vec<Frame<'_, G>> {
    let mut path = vec![Frame {
        g: root,
        start: 0,
        depth: 0,
        index: 0,
    }];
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
        let (offset, c) = f.g.child(i).unwrap();
        let start = f.start + offset;
        if range.end > start + c.width() {
            break;
        }
        path.push(Frame {
            g: c,
            start,
            depth: g.child_depth(n, f.depth),
            index: i,
        })
    }
    path
}
/// Split a parsed fragment's errors into the smallest regions that the grammar
/// recovers the same way alone. `whole` is the fragment's place in the tree.
/// Parses no more text than the fragment holds. None if any error depends on
/// text that can't be separated from the rest of the fragment.
fn isolate<G: Grammar>(
    g: G,
    root: &Green<G>,
    whole: Range<usize>,
    diagnostics: &[Diagnostic<G::Token>],
    work: &mut Work,
) -> Option<Vec<Region>> {
    if diagnostics.len() >= MAX_DIAGNOSTICS {
        return None;
    }
    let mut regions: Vec<Region> = Vec::new();
    let mut budget = whole.len();
    let mut buf = Vec::new();
    let mut next = 0;
    while next < diagnostics.len() {
        let mut first = next;
        let mut target = diagnostics[next].range.clone();
        'search: loop {
            for f in path_to(g, root, target.clone()).iter().rev() {
                let Kind::Node(n) = f.g.kind() else { continue };
                let local = target.start - f.start..target.end - f.start;
                let Some(w) = g.window(f.g, local.clone()) else {
                    continue;
                };
                if w.children.start > w.children.end || w.children.end > f.g.child_count() {
                    continue;
                }
                let start = f.start + f.g.boundary(w.children.start)?;
                let end = f.start + f.g.boundary(w.children.end)?;
                if start > target.start || end < target.end {
                    continue;
                }
                if start <= whole.start && end >= whole.end {
                    return None;
                }
                // Regions that meet become one.
                if let Some(r) = regions.pop_if(|r| r.range.end >= start) {
                    first -= r.errors;
                    target = target.start.min(r.range.start)..target.end.max(r.range.end);
                    continue 'search;
                }
                budget = budget.checked_sub(end - start)?;
                work.submitted = work.submitted.saturating_add(end - start);
                buf.clear();
                for i in w.children.clone() {
                    f.g.child(i)?.1.append(&mut buf)
                }
                let depth = g.child_depth(n, f.depth);
                let Ok(alone) = parse(g, w.entry, depth, &buf, work) else {
                    continue;
                };
                let errors = alone.diagnostics.len();
                if first + errors <= next {
                    continue;
                }
                // The grammar promises this. See `Grammar`.
                debug_assert!(
                    diagnostics[first..first + errors]
                        .iter()
                        .map(|d| (d.kind, d.range.clone()))
                        .eq(alone
                            .diagnostics
                            .iter()
                            .map(|d| (d.kind, d.range.start + start..d.range.end + start)))
                        && alone.tree.child_count() == w.children.len()
                        && w.children.clone().enumerate().all(|(i, j)| {
                            same_shape(alone.tree.child(i).unwrap().1, f.g.child(j).unwrap().1)
                        }),
                    "a recovered fragment depends on the text around it"
                );
                regions.push(Region {
                    range: start..end,
                    errors,
                });
                next = first + errors;
                break 'search;
            }
            return None;
        }
    }
    Some(regions)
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
                regions: isolate(
                    grammar,
                    &parsed.tree,
                    0..src.len(),
                    &parsed.diagnostics,
                    &mut work,
                ),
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
                    regions: None,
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
        let lang = self.grammar;
        let full_only = self.regions.is_none();
        let regions = self.regions.as_deref().unwrap_or_default();
        // Regions that meet a range, including at its ends.
        let meeting = |r: &Range<usize>| {
            regions.partition_point(|x| x.range.end < r.start)
                ..regions.partition_point(|x| x.range.start <= r.end)
        };
        // Reparse every region the edit touches, and any that those touch.
        let mut affected = range.clone();
        let mut touched = 0..0;
        loop {
            let found = meeting(&affected);
            if found.is_empty() || found == touched {
                break;
            }
            affected = affected.start.min(regions[found.start].range.start)
                ..affected.end.max(regions[found.end - 1].range.end);
            touched = found;
        }
        let path = if full_only {
            vec![Frame {
                g: &self.green,
                start: 0,
                depth: 0,
                index: 0,
            }]
        } else {
            path_to(lang, &self.green, affected.clone())
        };
        let mut buf = Vec::new();
        for j in (0..path.len()).rev() {
            let f = &path[j];
            let local = affected.start - f.start..affected.end - f.start;
            // A sibling window is tried before reparsing an entire group.
            let window = if !full_only {
                lang.window(f.g, local.clone())
            } else {
                None
            };
            let slot = if j == 0 {
                Some(lang.root())
            } else if !touched.is_empty() || (j == 1 && f.g.width() == self.width()) {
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
                // Limit failed speculative parses for malformed nested input.
                if !root && work.attempts >= 8 {
                    continue;
                }
                buf.clear();
                let mut start = f.start;
                let mut depth = f.depth;
                if let Some(r) = &children {
                    let Kind::Node(n) = f.g.kind() else { continue };
                    if r.start > r.end || r.end > f.g.child_count() {
                        continue;
                    }
                    let a = f.g.boundary(r.start)?;
                    let b = f.g.boundary(r.end)?;
                    if a > local.start || b < local.end {
                        continue;
                    }
                    start += a;
                    depth = lang.child_depth(n, depth);
                    for i in r.clone() {
                        f.g.child(i)?.1.append(&mut buf)
                    }
                } else {
                    f.g.append(&mut buf)
                }
                let cut = range.start - start..range.end - start;
                if buf[cut.clone()] == *insert {
                    work.mode = Mode::Unchanged;
                    work.old = range.clone();
                    work.new = range.clone();
                    return Some(Self {
                        work,
                        ..self.clone()
                    });
                }
                let old_end = start + buf.len();
                // The fragment can hold regions the edit doesn't touch. It must
                // hold each one whole. At the fragment's ends that's unclear,
                // because a missing token has no width.
                let replaced = meeting(&(start..old_end));
                if !root
                    && replaced.clone().any(|i| {
                        let r = &regions[i].range;
                        !touched.contains(&i) && (r.start <= start || r.end >= old_end)
                    })
                {
                    continue;
                }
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
                let mut found = parsed.diagnostics;
                for d in &mut found {
                    d.range.start += start;
                    d.range.end += start
                }
                let mut fresh = Vec::new();
                if !found.is_empty() {
                    let whole = work.new.clone();
                    fresh =
                        isolate(lang, &g, whole.clone(), &found, &mut work).unwrap_or_else(|| {
                            vec![Region {
                                range: whole,
                                errors: found.len(),
                            }]
                        })
                }
                // Keep the errors on either side, and move the later ones.
                let count = |r: &[Region]| r.iter().map(|x| x.errors).sum::<usize>();
                let first = count(&regions[..replaced.start]);
                let last = first + count(&regions[replaced.clone()]);
                let moved = |r: &Range<usize>| {
                    let at = |p: usize| p - range.len() + insert.len();
                    at(r.start)..at(r.end)
                };
                fresh.extend(regions[replaced.end..].iter().map(|r| Region {
                    range: moved(&r.range),
                    errors: r.errors,
                }));
                found.extend(self.diagnostics[last..].iter().map(|d| Diagnostic {
                    kind: d.kind,
                    range: moved(&d.range),
                }));
                let mut regions = regions[..replaced.start].to_vec();
                regions.append(&mut fresh);
                let mut diagnostics = self.diagnostics[..first].to_vec();
                diagnostics.append(&mut found);
                diagnostics.truncate(MAX_DIAGNOSTICS);
                return Some(Self {
                    runs: self.runs.splice(work.old.clone(), parsed.runs),
                    grammar: lang,
                    green: g,
                    regions: (diagnostics.len() < MAX_DIAGNOSTICS).then_some(regions),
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
    fn stream_range(&self, r: Range<usize>, f: &mut dyn FnMut(&[u16])) {
        match &self.0 {
            Data::Group(_, s) => {
                sequence::visit_range(s, r, &mut |child, part| child.stream_range(part, f))
            }
            _ => f(&self.text().unwrap()[r]),
        }
    }
}
