//! A green element has a width, with no parent or absolute position. A red
//! occurrence adds a snapshot, parent path, index, and absolute start.
use super::{Arc, Document, Language, Line, Place, sequence::*};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind<K, N> {
    Document,
    Branch,
    Node(N),
    Token(K),
}
pub type ElementKind<L> = Kind<<L as Language>::Token, <L as Language>::Syntax>;
/// A branch, and which one it is among those that its first line opens.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Branch<N> {
    level: u32,
    index: u32,
    kind: Option<N>,
}
type Group<L> = Option<Branch<<L as Language>::Syntax>>;
#[derive(Clone)]
pub struct Green<L: Language>(Data<L>);
#[derive(Clone)]
enum Data<L: Language> {
    /// Without a branch it is the document.
    Group(Group<L>, Seq<Green<L>>),
    /// A branch with one line, which opened it. The line can have opened more
    /// inside it.
    Single(Arc<Line<L>>, u32),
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
    fn group(name: Group<L>, children: Seq<Self>) -> Self {
        if let Some(b) = name
            && len(&children) == 1
        {
            match &at(children.as_ref().unwrap(), 0).1.0 {
                Data::Physical(row) => return Self(Data::Single(row.clone(), b.index)),
                Data::Single(row, i) if *i > 0 => {
                    return Self(Data::Single(row.clone(), b.index));
                }
                _ => {}
            }
        }
        Self(Data::Group(name, children))
    }
    /// The only thing in a branch with one line.
    fn only(row: &Arc<Line<L>>, i: u32) -> Self {
        Self(if row.group(i as usize + 1).is_some() {
            Data::Single(row.clone(), i + 1)
        } else {
            Data::Physical(row.clone())
        })
    }
    fn sequence(&self) -> Seq<Self> {
        match &self.0 {
            Data::Group(_, s) => s.clone(),
            Data::Single(row, i) => bulk(&[Self::only(row, *i)]),
            _ => unreachable!(),
        }
    }
    fn branch(&self) -> Group<L> {
        match &self.0 {
            Data::Group(b, _) => *b,
            Data::Single(row, i) => branch(row, *i as usize),
            _ => None,
        }
    }
    fn level(&self) -> Option<usize> {
        match &self.0 {
            Data::Physical(row) => row.level(),
            _ => self.branch().map(|b| b.level as usize),
        }
    }
    pub fn width(&self) -> usize {
        match &self.0 {
            Data::Group(_, s) => width(s),
            Data::Single(r, _) | Data::Physical(r) => r.source.len(),
            Data::Token(r, i) => r.tokens.iter().nth(*i).unwrap().width,
        }
    }
    pub fn kind(&self) -> ElementKind<L> {
        match &self.0 {
            Data::Group(None, _) => Kind::Document,
            Data::Group(..) | Data::Single(..) => {
                let kind = self.branch().and_then(|b| b.kind);
                kind.map_or(Kind::Branch, Kind::Node)
            }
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
            Data::Single(..) => 1,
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
            Data::Single(r, i) => (0, Self::only(r, *i)),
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
            (Data::Physical(a), Data::Physical(b)) => Arc::ptr_eq(a, b),
            (Data::Single(a, i), Data::Single(b, j)) => i == j && Arc::ptr_eq(a, b),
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
    fn first_line(&self) -> &Arc<Line<L>> {
        let mut g = self;
        loop {
            match &g.0 {
                Data::Group(_, s) => g = at(s.as_ref().unwrap(), 0).1,
                Data::Single(r, _) | Data::Physical(r) | Data::Token(r, _) => return r,
            }
        }
    }
    /// Where the text of an element that starts at `start` ends, without the
    /// blank lines and the line break after it.
    fn text_end(&self, start: usize) -> Option<usize> {
        match &self.0 {
            Data::Group(_, s) => {
                let s = s.as_ref()?;
                (0..s.count).rev().find_map(|i| {
                    let (offset, g) = at(s, i);
                    g.text_end(start + offset)
                })
            }
            Data::Single(r, _) | Data::Physical(r) => {
                let line = &r.source;
                let line = line.strip_suffix(&[10]).unwrap_or(line);
                let line = line.strip_suffix(&[13]).unwrap_or(line);
                (!r.language.blank(&r.syntax)).then_some(start + line.len())
            }
            Data::Token(..) => unreachable!(),
        }
    }
    pub(crate) fn visit_nodes(
        &self,
        language: L,
        range: &std::ops::Range<usize>,
        f: &mut dyn FnMut(ElementKind<L>, std::ops::Range<usize>, usize),
    ) {
        let touches = |r: &std::ops::Range<usize>| r.start <= range.end && range.start <= r.end;
        f(Kind::Document, 0..self.width(), 0);
        if let Data::Group(_, s) = &self.0 {
            let mut f = |kind, r, depth| {
                if touches(&r) {
                    f(kind, r, depth)
                }
            };
            children(s, 0, 0, 1, language, range, &mut f)
        }
    }
    fn hit(&self, offset: usize) -> (usize, usize, Self) {
        let i = match &self.0 {
            Data::Group(_, s) => locate(s.as_ref().unwrap(), offset),
            Data::Single(..) => 0,
            _ => unreachable!(),
        };
        let (p, g) = self.child(i).unwrap();
        (i, p, g)
    }
}
type Visit<'a, L> = &'a mut dyn FnMut(ElementKind<L>, std::ops::Range<usize>, usize);
/// The tokens of a line between two offsets.
fn tokens<L: Language>(
    row: &Line<L>,
    start: usize,
    part: std::ops::Range<usize>,
    depth: usize,
    f: Visit<'_, L>,
) {
    let mut at = 0;
    for t in row.tokens.iter() {
        if part.contains(&at) {
            f(Kind::Token(t.kind), start + at..start + at + t.width, depth)
        }
        at += t.width
    }
}
/// What is in a branch, whose first line comes before it by `skip`.
fn children<L: Language>(
    s: &Seq<Green<L>>,
    start: usize,
    skip: usize,
    depth: usize,
    language: L,
    range: &std::ops::Range<usize>,
    f: Visit<'_, L>,
) {
    visit_touching(s, start, range, &mut |g, at| {
        let skip = if at == start { skip } else { 0 };
        let (row, index, inner) = match &g.0 {
            Data::Physical(row) => {
                let margin = language.margin(row).max(skip);
                tokens(row, at, skip..margin, depth, f);
                let skip = margin;
                let end = g.text_end(at).unwrap_or(at + skip).max(at + skip);
                f(Kind::Node(row.syntax.kind), at + skip..end, depth);
                if !language.inside(&[(at, row)], skip, &mut |k, r, d| f(k, r, depth + 1 + d)) {
                    tokens(row, at, skip..row.source.len() + 1, depth + 1, f)
                }
                return;
            }
            Data::Single(row, i) => (row, *i, bulk(&[Green::only(row, *i)])),
            Data::Group(b, s) => (g.first_line(), b.unwrap().index, s.clone()),
            Data::Token(..) => unreachable!(),
        };
        let opened = row.group(index as usize).unwrap();
        tokens(row, at, skip..opened.start, depth, f);
        let from = at + opened.start;
        let end = g.text_end(at).unwrap_or(from).max(from);
        f(
            opened.kind.map_or(Kind::Branch, Kind::Node),
            from..end,
            depth,
        );
        // A block is read as a whole, and may be longer than the range.
        if opened.kind.is_some() && row.group(index as usize + 1).is_none() {
            let mut rows = vec![];
            let mut pos = at;
            visit(&inner, &mut |g| {
                if let Data::Physical(row) = &g.0 {
                    rows.push((pos, row.clone()));
                    pos += row.source.len();
                    return true;
                }
                false
            });
            if rows.len() == len(&inner) {
                let rows: Vec<_> = rows.iter().map(|(at, row)| (*at, &**row)).collect();
                if language.inside(&rows, opened.start, &mut |k, r, d| f(k, r, depth + 1 + d)) {
                    return;
                }
            }
        }
        children(&inner, at, opened.start, depth + 1, language, range, f)
    })
}
fn branch<L: Language>(row: &Line<L>, i: usize) -> Group<L> {
    row.group(i).map(|g| Branch {
        level: g.level as u32,
        index: i as u32,
        kind: g.kind,
    })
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
                Data::Single(..) => 0,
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
    branch: Group<L>,
    left: Seq<Green<L>>,
    pending: Vec<Green<L>>,
    original: Option<Green<L>>,
}
impl<L: Language> Frame<L> {
    fn level(&self) -> Option<usize> {
        self.branch.map(|b| b.level as usize)
    }
    fn new(branch: Group<L>) -> Self {
        Self {
            branch,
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
        Green::group(self.branch, join(self.left, bulk(&self.pending)))
    }
    fn extend(&mut self, seq: Seq<Green<L>>) {
        self.original = None;
        self.left = join(join(self.left.take(), bulk(&self.pending)), seq);
        self.pending.clear();
    }
}
fn close<L: Language>(stack: &mut Vec<Frame<L>>, level: Option<usize>) {
    while stack.len() > 1 && stack.last().unwrap().level() >= level {
        let g = stack.pop().unwrap().seal();
        stack.last_mut().unwrap().pending.push(g);
    }
}
/// Whether two lines have the same role in the tree.
fn same<L: Language>(a: &Line<L>, b: &Line<L>) -> bool {
    a.place() == b.place()
        && (0..)
            .map(|i| (branch(a, i), branch(b, i)))
            .find(|(x, y)| x != y || x.is_none())
            .is_some_and(|(x, y)| x == y)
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
    if pos != 0 || width != n.width() || !same(line, self_line(&n)) {
        return None;
    }
    let mut g = Green(Data::Physical(line.clone()));
    for (parent, i) in path.into_iter().rev() {
        g = match parent.0 {
            Data::Single(_, i) => Green(Data::Single(line.clone(), i)),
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
        lines.windows(2).all(|w| match w[0].place() {
            Place::Ends(max) => w[1].level().is_some_and(|next| next <= max),
            _ => true,
        }),
        "a line stays or is deeper after one that ended branches"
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
        let group = next.branch();
        let level = group.map(|b| b.level as usize);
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
        stack.push(Frame::new(group));
        pos -= offset;
        n = next
    }
    for (i, row) in lines.iter().enumerate() {
        if let Some(level) = row.level() {
            close(&mut stack, Some(level));
        }
        // The next line can close some of the branches right away.
        let next = match lines.get(i + 1) {
            Some(next) => next.level(),
            None => (to == old.width()).then_some(0),
        };
        let mut whole = Data::Physical(row.clone());
        for group in (0..).map_while(|i| branch(row, i)) {
            if next.is_some_and(|next| next <= group.level as usize) {
                whole = Data::Single(row.clone(), group.index);
                break;
            }
            stack.push(Frame::new(Some(group)))
        }
        stack.last_mut().unwrap().pending.push(Green(whole));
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
                    .is_none_or(|level| Some(level) > f.level())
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
    Green::group(None, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Lexer, Syntax, Token, TokenKind, TokenSink};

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
        fn lexer(self) -> Row {
            self
        }
        fn parse(self, s: &[u16], _: &[Token<Row>]) -> Syntax<()> {
            Syntax {
                kind: (),
                level: usize::from(s[0] == 32),
            }
        }
        fn place(self, s: &Syntax<()>, _: &(), _: &()) -> Place {
            Place::Opens(s.level)
        }
    }
    impl Lexer for Row {
        type Kind = Row;
        type State = ();
        fn lex(self, s: &[u16], _: &mut (), out: &mut TokenSink<Row>) {
            out.emit(Row, s.len())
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
