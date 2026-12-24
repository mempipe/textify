//! A green element has a width, with no parent or absolute position. A red
//! occurrence adds a snapshot, parent path, index, and absolute start.
use super::{Arc, Document, Language, Line, sequence::*};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind<K, N> {
    Document,
    Branch,
    Node(N),
    Token(K),
}
pub type ElementKind<L> = Kind<<L as Language>::Token, <L as Language>::Syntax>;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Document,
    Branch,
}
#[derive(Clone)]
pub struct Green<L: Language>(Data<L>);
#[derive(Clone)]
enum Data<L: Language> {
    Group(Group, Seq<Green<L>>),
    Single(Arc<Line<L>>),
    Physical(Arc<Line<L>>),
    Token(Arc<Line<L>>, usize),
}
impl<L: Language> Piece for Green<L> {
    type Breaks = ();
    fn width(&self) -> usize {
        self.width()
    }
}
impl<L: Language> Green<L> {
    fn group(name: Group, children: Seq<Self>) -> Self {
        if name == Group::Branch
            && len(&children) == 1
            && let Data::Physical(row) = &at(children.as_ref().unwrap(), 0).1.0
        {
            return Self(Data::Single(row.clone()));
        }
        Self(Data::Group(name, children))
    }
    fn sequence(&self) -> Seq<Self> {
        match &self.0 {
            Data::Group(_, s) => s.clone(),
            Data::Single(row) => bulk(&[Self(Data::Physical(row.clone()))]),
            _ => unreachable!(),
        }
    }
    fn branch_level(&self) -> Option<usize> {
        match &self.0 {
            Data::Group(Group::Branch, s) => self_line(at(s.as_ref().unwrap(), 0).1).branch(),
            Data::Single(row) => row.branch(),
            _ => None,
        }
    }
    fn level(&self) -> Option<usize> {
        match &self.0 {
            Data::Physical(row) => row.level(),
            _ => self.branch_level(),
        }
    }
    pub fn width(&self) -> usize {
        match &self.0 {
            Data::Group(_, s) => width(s),
            Data::Single(r) | Data::Physical(r) => r.source.len(),
            Data::Token(r, i) => r.tokens.iter().nth(*i).unwrap().width,
        }
    }
    pub fn kind(&self) -> ElementKind<L> {
        match &self.0 {
            Data::Group(Group::Document, _) => Kind::Document,
            Data::Group(Group::Branch, _) => Kind::Branch,
            Data::Single(_) => Kind::Branch,
            Data::Physical(r) => Kind::Node(r.syntax.kind),
            Data::Token(r, i) => Kind::Token(r.tokens.iter().nth(*i).unwrap().kind),
        }
    }
    pub fn is_token(&self) -> bool {
        matches!(self.0, Data::Token(..))
    }
    pub fn text(&self) -> Option<&[u16]> {
        match &self.0 {
            Data::Physical(r) => Some(&r.source),
            Data::Token(r, i) => {
                let a: usize = r.tokens.iter().take(*i).map(|t| t.width).sum();
                Some(&r.source[a..a + self.width()])
            }
            _ => None,
        }
    }
    pub fn child_count(&self) -> usize {
        match &self.0 {
            Data::Group(_, s) => len(s),
            Data::Single(_) => 1,
            Data::Physical(r) => r.tokens.len(),
            Data::Token(..) => 0,
        }
    }
    pub fn child(&self, i: usize) -> Option<(usize, Self)> {
        if i >= self.child_count() {
            return None;
        }
        Some(match &self.0 {
            Data::Group(_, s) => {
                let (offset, g) = at(s.as_ref()?, i);
                (offset, g.clone())
            }
            Data::Single(r) => (0, Self(Data::Physical(r.clone()))),
            Data::Physical(r) => (
                r.tokens.iter().take(i).map(|t| t.width).sum(),
                Self(Data::Token(r.clone(), i)),
            ),
            _ => return None,
        })
    }
    pub fn shares(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Data::Group(k, Some(a)), Data::Group(j, Some(b))) => k == j && Arc::ptr_eq(a, b),
            (Data::Single(a), Data::Single(b)) | (Data::Physical(a), Data::Physical(b)) => {
                Arc::ptr_eq(a, b)
            }
            (Data::Token(a, i), Data::Token(b, j)) => i == j && Arc::ptr_eq(a, b),
            _ => false,
        }
    }
    /// This element and all in it, parents first. Branches can be nested as
    /// deep as the text is indented, so this keeps a stack of its own.
    pub(crate) fn visit(&self, f: &mut dyn FnMut(ElementKind<L>, std::ops::Range<usize>, usize)) {
        f(self.kind(), 0..self.width(), 0);
        let mut open = vec![(self.clone(), 0, 0)];
        while let Some((parent, start, index)) = open.last_mut() {
            let Some((offset, child)) = parent.child(*index) else {
                open.pop();
                continue;
            };
            *index += 1;
            let mut at = *start + offset;
            let depth = open.len();
            f(child.kind(), at..at + child.width(), depth);
            if let Data::Physical(r) = &child.0 {
                for t in r.tokens.iter() {
                    f(Kind::Token(t.kind), at..at + t.width, depth + 1);
                    at += t.width
                }
            } else {
                open.push((child, at, 0))
            }
        }
    }
    fn hit(&self, offset: usize) -> (usize, usize, Self) {
        let i = match &self.0 {
            Data::Group(_, s) => locate(s.as_ref().unwrap(), offset),
            Data::Single(_) => 0,
            _ => unreachable!(),
        };
        let (p, g) = self.child(i).unwrap();
        (i, p, g)
    }
}
fn self_line<L: Language>(g: &Green<L>) -> &Line<L> {
    if let Data::Physical(r) = &g.0 {
        r
    } else {
        unreachable!()
    }
}
#[derive(Clone)]
pub struct Red<'a, L: Language> {
    pub(crate) doc: &'a Document<L>,
    g: Green<L>,
    start: usize,
    index: usize,
    parent: Option<Arc<Red<'a, L>>>,
}
impl<'a, L: Language> Red<'a, L> {
    pub(crate) fn new(doc: &'a Document<L>) -> Self {
        Self {
            doc,
            g: doc.green.clone(),
            start: 0,
            index: 0,
            parent: None,
        }
    }
    pub fn green(&self) -> &Green<L> {
        &self.g
    }
    pub fn parent(&self) -> Option<&Self> {
        self.parent.as_deref()
    }
    pub fn index(&self) -> usize {
        self.index
    }
    pub fn range(&self) -> std::ops::Range<usize> {
        self.start..self.start + self.g.width()
    }
    pub fn child(&self, index: usize) -> Option<Self> {
        let (rel, g) = self.g.child(index)?;
        Some(Self {
            doc: self.doc,
            g,
            start: self.start + rel,
            index,
            parent: Some(Arc::new(self.clone())),
        })
    }
    /// Depth-first, lossless tokens in source order, using one cursor per depth.
    pub fn leaves(&self) -> impl Iterator<Item = Self> + 'a {
        // Siblings can all point to one red parent, even when a caller
        // retains a returned token beyond the lifetime of this iterator.
        let mut stack = Vec::new();
        let mut single = None;
        if self.g.is_token() {
            single = Some(self.clone())
        } else {
            stack.push((Arc::new(self.clone()), 0))
        }
        std::iter::from_fn(move || {
            if single.is_some() {
                return single.take();
            }
            loop {
                let (parent, index) = stack.last_mut()?;
                let Some((offset, g)) = parent.g.child(*index) else {
                    stack.pop();
                    continue;
                };
                let child = Self {
                    doc: parent.doc,
                    start: parent.start + offset,
                    index: *index,
                    g,
                    parent: Some(parent.clone()),
                };
                *index += 1;
                if child.g.is_token() {
                    return Some(child);
                }
                stack.push((Arc::new(child), 0));
            }
        })
    }
    pub fn token_at(&self, pos: usize) -> Option<Self> {
        if !self.range().contains(&pos) {
            return None;
        }
        let mut n = self.clone();
        while !n.g.is_token() {
            let p = pos - n.start;
            let i = match &n.g.0 {
                Data::Group(_, s) => locate(s.as_ref()?, p),
                Data::Single(_) => 0,
                Data::Physical(row) => {
                    let mut x = 0;
                    row.tokens.iter().position(|t| {
                        x += t.width;
                        x > p
                    })?
                }
                _ => unreachable!(),
            };
            n = n.child(i)?;
        }
        Some(n)
    }
}

struct Frame<L: Language> {
    level: Option<usize>,
    left: Seq<Green<L>>,
    pending: Vec<Green<L>>,
    original: Option<Green<L>>,
}
impl<L: Language> Frame<L> {
    fn new(level: Option<usize>) -> Self {
        Self {
            level,
            left: None,
            pending: vec![],
            original: None,
        }
    }
    fn seal(self) -> Green<L> {
        let n = len(&self.left);
        if let Some(old) = self.original
            && old.child_count() == n + self.pending.len()
            && self
                .pending
                .iter()
                .enumerate()
                .all(|(i, g)| old.child(n + i).unwrap().1.shares(g))
        {
            return old;
        }
        if self.level.is_some()
            && n == 0
            && self.pending.len() == 1
            && let Data::Physical(r) = &self.pending[0].0
        {
            return Green(Data::Single(r.clone()));
        }
        Green::group(
            if self.level.is_some() {
                Group::Branch
            } else {
                Group::Document
            },
            join(self.left, bulk(&self.pending)),
        )
    }
    fn extend(&mut self, seq: Seq<Green<L>>) {
        self.original = None;
        self.left = join(join(self.left.take(), bulk(&self.pending)), seq);
        self.pending.clear();
    }
}
fn close<L: Language>(stack: &mut Vec<Frame<L>>, level: Option<usize>) {
    while stack.len() > 1 && stack.last().unwrap().level >= level {
        let g = stack.pop().unwrap().seal();
        stack.last_mut().unwrap().pending.push(g);
    }
}
// Fast path for a physical line retaining its structural role.
fn substitute<L: Language>(
    old: &Green<L>,
    mut pos: usize,
    width: usize,
    line: &Arc<Line<L>>,
) -> Option<Green<L>> {
    let mut path = Vec::new();
    let mut n = old.clone();
    while !matches!(n.0, Data::Physical(_)) {
        let (i, offset, next) = n.hit(pos);
        path.push((n, i));
        n = next;
        pos -= offset;
    }
    let row = self_line(&n);
    if pos != 0
        || width != n.width()
        || (line.branch(), line.level()) != (row.branch(), row.level())
    {
        return None;
    }
    let mut g = Green(Data::Physical(line.clone()));
    for (parent, i) in path.into_iter().rev() {
        g = match parent.0 {
            Data::Single(_) => Green(Data::Single(line.clone())),
            Data::Group(k, Some(s)) => Green(Data::Group(k, Some(replace(&s, i, g)))),
            _ => unreachable!(),
        }
    }
    Some(g)
}
pub(crate) fn patch<L: Language>(
    old: &Green<L>,
    from: usize,
    to: usize,
    lines: &[Arc<Line<L>>],
) -> Green<L> {
    // Grafting relies on this.
    debug_assert!(
        lines.windows(2).all(|w| {
            let level = w[0].level().filter(|_| w[0].branch().is_none());
            level.is_none_or(|max| w[1].level().is_some_and(|next| next <= max))
        }),
        "a line's level is higher than the one before it allows"
    );
    if from < to
        && lines.len() == 1
        && let Some(g) = substitute(old, from, to - from, &lines[0])
    {
        return g;
    }
    let mut stack = vec![Frame::new(None)];
    let mut pos = from;
    let mut n = old.clone();
    // Restore the open indentation stack at the left cut.
    while pos > 0 {
        let (i, offset, next) = n.hit(pos - 1);
        let level = next.branch_level();
        let f = stack.last_mut().unwrap();
        // If the first replacement already closes this complete branch, keep
        // it intact in the prefix instead of reopening and immediately sealing.
        if pos == offset + next.width()
            && let Some(depth) = level
            && lines
                .first()
                .and_then(|r| r.level())
                .is_some_and(|new| new <= depth)
        {
            f.left = split(n.sequence(), i + 1).0;
            f.original = Some(n);
            break;
        }
        f.left = split(n.sequence(), i + usize::from(level.is_none())).0;
        f.original = Some(n);
        if level.is_none() {
            break;
        }
        stack.push(Frame::new(level));
        pos -= offset;
        n = next
    }
    for (i, row) in lines.iter().enumerate() {
        if let Some(level) = row.level() {
            close(&mut stack, Some(level));
        }
        if let Some(level) = row.branch() {
            if i + 1 == lines.len() && to == old.width()
                || lines
                    .get(i + 1)
                    .and_then(|r| r.level())
                    .is_some_and(|next| next <= level)
            {
                stack
                    .last_mut()
                    .unwrap()
                    .pending
                    .push(Green(Data::Single(row.clone())));
                continue;
            }
            stack.push(Frame::new(Some(level)))
        }
        stack
            .last_mut()
            .unwrap()
            .pending
            .push(Green(Data::Physical(row.clone())));
    }
    // Expose only boundary paths. Levels are nonincreasing in each
    // sibling run, so binary search can graft whole unaffected sequences.
    let mut tails = vec![];
    let mut n = old.clone();
    pos = to;
    while pos < n.width() {
        let (i, start, next) = n.hit(pos);
        let first = i + usize::from(start != pos);
        if first < n.child_count() {
            tails.push(split(n.sequence(), first).1)
        }
        if start == pos {
            break;
        }
        n = next;
        pos -= start;
    }
    for tail in tails.into_iter().rev() {
        let mut rest = tail;
        while let Some(t) = rest {
            if let Some(level) = at(&t, 0).1.level() {
                close(&mut stack, Some(level))
            }
            let f = stack.last_mut().unwrap();
            let fits = |i| {
                at(&t, i)
                    .1
                    .level()
                    .is_none_or(|level| Some(level) > f.level)
            };
            let mut hi = t.count;
            let mut lo = if fits(hi - 1) { hi } else { 1 };
            while lo < hi {
                let mid = (lo + hi) / 2;
                if fits(mid) { lo = mid + 1 } else { hi = mid }
            }
            let (run, tail) = split(Some(t), lo);
            f.extend(run);
            rest = tail
        }
    }
    close(&mut stack, None);
    stack.pop().unwrap().seal()
}
pub(crate) fn empty<L: Language>() -> Green<L> {
    Green::group(Group::Document, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lexer, Parser, Syntax, Token, TokenKind, TokenSink};

    // No language crate dependency. A single token forms a row, with the
    // first code unit deciding whether the row is a child or a root.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    struct Row;
    impl TokenKind for Row {
        const ALL: &'static [Self] = &[Row];
        fn id(self) -> u16 {
            0
        }
    }
    impl Language for Row {
        type Token = Row;
        type Syntax = ();
        type Lexer = Row;
        type Parser = Row;
        fn lexer(self) -> Row {
            self
        }
        fn parser(self) -> Row {
            self
        }
    }
    impl Lexer for Row {
        type Kind = Row;
        type State = ();
        fn lex(self, s: &[u16], _: &mut (), out: &mut TokenSink<Row>) {
            out.emit(Row, s.len())
        }
    }
    impl Parser for Row {
        type Token = Row;
        type Kind = ();
        type State = ();
        fn parse(self, s: &[u16], _: &[Token<Row>], _: &mut ()) -> Syntax<()> {
            Syntax {
                kind: (),
                level: usize::from(s[0] == 32),
            }
        }
        fn branch(self, s: &Syntax<()>) -> Option<usize> {
            Some(s.level)
        }
    }
    fn parse(s: &str) -> Document<Row> {
        Document::new(Row, &s.encode_utf16().collect::<Vec<_>>())
    }
    #[test]
    fn cache_capacity_and_widths() {
        let d = parse(&(1..400).map(|n| "z".repeat(n) + "\n").collect::<String>());
        assert_eq!(d.cache.lock().unwrap().len(), 256);
        for (n, bytes) in [(65535, 4), (65536, 8)] {
            let d = parse(&"x".repeat(n));
            assert_eq!(d.line(0).unwrap().1.tokens.bytes(), bytes);
            assert_eq!(d.red().token_at(n - 1).unwrap().range(), 0..n);
        }
    }
    #[test]
    fn a_range_reads_only_the_blocks_it_touches() {
        let d = parse(&("Root\n".to_owned() + &"  x\n".repeat(10000)));
        let looked = |range: std::ops::Range<usize>, tokens: usize| {
            let mut found = 0;
            LOOKED.set(0);
            d.visit_tokens(range, &mut |_, _| found += 1).unwrap();
            assert_eq!(found, tokens);
            LOOKED.get()
        };
        let pos = d.line(5000).unwrap().0;
        assert!(looked(pos..pos + 160, 40) < 200);
        assert!(looked(d.width()..d.width(), 0) < 200);
        assert!(looked(0..d.width(), 10001) > 10000);
    }
    #[test]
    fn balanced_sharing() {
        let d = parse(&("Root\n".to_owned() + &"  x\n".repeat(10000)));
        let blocks = |d: &Document<Row>| {
            let mut out = vec![];
            leaves(&d.green().child(0).unwrap().1.sequence(), &mut out);
            out
        };
        let a = blocks(&d);
        let pos = d.line(5000).unwrap().0 + 2;
        let next = d.edit(pos..pos + 1, &[65, 66]).unwrap();
        let b = blocks(&next);
        assert_eq!(a.len(), 256);
        assert_eq!(a.iter().filter(|p| !b.contains(p)).count(), 1);
        let mut d = next;
        for i in 0..300 {
            let pos = d.line(2 + i * 27).unwrap().0;
            d = d.edit(pos..pos, &[32, 32, 89, 10]).unwrap();
            blocks(&d);
            leaves(&d.root, &mut vec![]);
        }
    }
}
