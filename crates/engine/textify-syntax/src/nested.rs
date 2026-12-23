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
/// unit that follows, and on nothing else. `groups` has the kinds of the groups
/// around the fragment, outermost first, and [`Builder::after`] has the unit.
///
/// Every token that [`Builder::issue`] makes must satisfy
/// [`TokenKind::is_error`].
pub trait Grammar: Copy {
    type Token: TokenKind;
    type Node: Copy + Eq + Debug;
    type Entry: Copy;
    fn root(self) -> Self::Entry;
    /// Parse the entire selected input or return the first error offset.
    fn parse(
        self,
        entry: Self::Entry,
        groups: &[Self::Node],
        b: &mut Builder<'_, Self>,
    ) -> Result<(), usize>;
    /// Optional recovery after strict parsing fails. A fragment may recover
    /// only when its boundaries remain safe. Emit at least one issue on success.
    /// Text that ends inside a string or a group is safe only at the end of the
    /// document. Anywhere else it is [`Recovered::Unfinished`].
    fn recover(
        self,
        _entry: Self::Entry,
        _groups: &[Self::Node],
        _b: &mut Builder<'_, Self>,
    ) -> Recovered {
        Recovered::No
    }
    /// Lossless fallback for a malformed root.
    fn error_kinds(self) -> (Self::Node, Self::Token);
    /// Safe entry point for a single child in the current parent.
    fn restart(self, _parent: &Green<Self>, _index: usize) -> Option<Self::Entry> {
        None
    }
    /// Optional sibling splice. The fragment must wrap the new children in
    /// one temporary group. The selected children include all affected trivia,
    /// and the child before the edit if it was read by the unit after it. For
    /// an edit that reaches further, select more of them.
    fn window(self, _parent: &Green<Self>, _edit: Range<usize>) -> Option<Window<Self::Entry>> {
        None
    }
}

/// What came of recovering a fragment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recovered {
    Yes,
    /// The text ended inside something that may go on. A window is tried again
    /// with more of the siblings after it.
    Unfinished,
    No,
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
    after: Option<u16>,
}
impl<'a, G: Grammar> Builder<'a, G> {
    /// The unit that follows this text in the document, or none at its end.
    pub fn after(&self) -> Option<u16> {
        self.after
    }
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
    groups: &[G::Node],
    (s, after): (&[u16], Option<u16>),
    work: &mut Work,
) -> Result<Parsed<G>, (usize, Recovered)> {
    let mut b = Builder {
        src: s,
        pack: Pack::new(s),
        pos: 0,
        items: Vec::new(),
        marks: Vec::new(),
        diagnostics: Vec::new(),
        stalled: 0,
        after,
    };
    let strict = g.parse(e, groups, &mut b);
    if strict.is_err() || b.pos != s.len() || b.items.len() != 1 || !b.marks.is_empty() {
        let error = strict.err().unwrap_or(b.pos);
        b.pos = 0;
        b.pack = Pack::new(s);
        b.items.clear();
        b.marks.clear();
        b.diagnostics.clear();
        b.stalled = 0;
        let recovered = g.recover(e, groups, &mut b);
        if recovered != Recovered::Yes {
            return Err((error, recovered));
        }
        if b.pos != s.len() || b.items.len() != 1 || !b.marks.is_empty() || b.diagnostics.is_empty()
        {
            return Err((error, Recovered::No));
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
    index: usize,
}

fn errors<G: Grammar>(g: &Green<G>) -> usize {
    match g.kind() {
        Kind::Token(k) => usize::from(k.is_error()),
        Kind::Node(_) => (0..g.child_count())
            .map(|i| errors(g.child(i).unwrap().1))
            .sum(),
    }
}
/// How much missing syntax ends the first `count` children, and whether they
/// have no text at all.
fn trailing<G: Grammar>(g: &Green<G>, count: usize) -> (usize, bool) {
    let mut found = 0;
    for i in (0..count).rev() {
        let c = g.child(i).unwrap().1;
        let (n, empty) = match c.kind() {
            Kind::Token(_) => (usize::from(c.width() == 0), c.width() == 0),
            Kind::Node(_) => trailing(c, c.child_count()),
        };
        found += n;
        if !empty {
            return (found, false);
        }
    }
    (found, true)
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
        match parse(grammar, grammar.root(), &[], (src, None), &mut work) {
            Ok(parsed) => Self {
                runs: parsed.runs,
                grammar,
                green: parsed.tree,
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
    /// Whether an error overlaps a range or touches it.
    fn error_near(&self, r: Range<usize>, cut_short: bool) -> bool {
        let near = |e: &Range<usize>| e.end >= r.start && e.start <= r.end;
        if !cut_short {
            return self.diagnostics.iter().any(|d| near(&d.range));
        }
        let mut found = false;
        let wider = r.start.saturating_sub(1)..(r.end + 1).min(self.width());
        self.green
            .visit_tokens(0, &wider, &mut |k, at| found |= k.is_error() && near(&at));
        found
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
            index: 0,
        }];
        let lang = self.grammar;
        // A full list may be cut short. The tree has the rest.
        let cut_short = self.diagnostics.len() == MAX_DIAGNOSTICS;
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
        let groups: Vec<_> = path
            .iter()
            .filter_map(|f| match f.g.kind() {
                Kind::Node(n) => Some(n),
                Kind::Token(_) => None,
            })
            .collect();
        let mut buf = Vec::new();
        for j in (0..path.len()).rev() {
            let f = &path[j];
            let local = range.start - f.start..range.end - f.start;
            // A sibling window is tried before reparsing an entire group.
            let mut window = lang.window(f.g, local.clone());
            let mut slot = if j == 0 {
                Some(lang.root())
            } else if j == 1 && f.g.width() == self.width() {
                None
            } else {
                lang.restart(path[j - 1].g, f.index)
            };
            loop {
                let (entry, children) = if let Some(w) = window.take() {
                    (w.entry, Some(w.children))
                } else if let Some(entry) = slot.take() {
                    (entry, None)
                } else {
                    break;
                };
                let root = j == 0 && children.is_none();
                let mut text = 0..f.g.width();
                if let Some(r) = &children {
                    if r.start > r.end || r.end > f.g.child_count() {
                        continue;
                    }
                    text = f.g.boundary(r.start)?..f.g.boundary(r.end)?;
                    if text.start > local.start || text.end < local.end {
                        continue;
                    }
                }
                let start = f.start + text.start;
                let old_end = f.start + text.end;
                // Failed attempts must cost little next to the full parse that
                // may follow. So only the first may be long, and only if it
                // stops before the document's end: a group left open there can
                // turn out to be closed at its last unit.
                let len = text.len() - range.len() + insert.len();
                let free = work.attempts == 0 && old_end < self.width();
                let limit = (size / 16).max(256);
                if !root && !free && work.submitted + len > limit {
                    continue;
                }
                let mut first = self.diagnostics.partition_point(|d| d.range.start < start);
                match &children {
                    // Missing syntax before a window can be where it starts.
                    Some(r) if !self.diagnostics.is_empty() => {
                        let (missing, empty) = trailing(f.g, r.start);
                        if empty && j > 0 {
                            continue;
                        }
                        first += missing
                    }
                    // A child can run into an error next to it.
                    None if !root && self.error_near(start..old_end, cut_short) => continue,
                    _ => (),
                }
                buf.clear();
                f.g.append_range(text.clone(), &mut buf)?;
                let cut = range.start - start..range.end - start;
                buf.splice(cut, insert.iter().copied());
                work.attempts += 1;
                work.submitted = work.submitted.saturating_add(buf.len());
                if root {
                    return Some(Self::full(lang, &buf, work));
                }
                let mut after = None;
                if old_end < self.width() {
                    self.visit_text(old_end..old_end + 1, &mut |s| after = Some(s[0]))?;
                }
                let around = &groups[..j + usize::from(children.is_some())];
                let parsed = match parse(lang, entry, around, (&buf, after), &mut work) {
                    Ok(parsed) => parsed,
                    Err((_, recovered)) => {
                        if let Some(r) = &children
                            && recovered == Recovered::Unfinished
                        {
                            // Take in as much again of what follows.
                            let end = (text.end + buf.len().max(1)).min(f.g.width());
                            let more = lang.window(f.g, local.start..end);
                            window = more.filter(|w| w.children.end > r.end);
                        }
                        continue;
                    }
                };
                let fragment = parsed.tree;
                let own: usize = match &children {
                    Some(r) if !self.diagnostics.is_empty() => {
                        r.clone().map(|i| errors(f.g.child(i).unwrap().1)).sum()
                    }
                    _ => 0,
                };
                let listed = self.diagnostics.len();
                let old = first.min(listed)..(first + own).min(listed);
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
                if cut_short && diagnostics.len() < MAX_DIAGNOSTICS {
                    // What is listed comes first. Go on from the last one.
                    let from = diagnostics.last().map_or(0, |d| d.range.start);
                    let mut skip = diagnostics.iter().filter(|d| d.range.start == from).count();
                    g.list_errors(0, from, &mut skip, &mut diagnostics)
                }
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
    /// List the errors from a position on, until the list is full.
    fn list_errors(
        &self,
        start: usize,
        from: usize,
        skip: &mut usize,
        out: &mut Vec<Diagnostic<G::Token>>,
    ) {
        match &self.0 {
            Data::Token(k, ..) if k.is_error() && start >= from => {
                if *skip > 0 {
                    *skip -= 1
                } else {
                    let range = start..start + self.width();
                    out.push(Diagnostic { kind: *k, range })
                }
            }
            Data::Token(..) => (),
            Data::Group(..) => {
                let at = from
                    .saturating_sub(start)
                    .min(self.width().saturating_sub(1));
                let mut i = self.covering(at).unwrap_or(0);
                // Empty children, and missing syntax at the end of one, can be
                // at the same place.
                while i > 0 && start + self.child(i).unwrap().0 >= from {
                    i -= 1
                }
                while i < self.child_count() && out.len() < MAX_DIAGNOSTICS {
                    let (at, c) = self.child(i).unwrap();
                    c.list_errors(start + at, from, skip, out);
                    i += 1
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
        fn parse(self, _: (), _: &[()], b: &mut Builder<'_, Self>) -> Result<(), usize> {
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
