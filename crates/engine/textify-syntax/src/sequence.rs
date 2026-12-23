//! Shared persistent measured sequence for both physical lines and syntax siblings.
use std::sync::Arc;
pub(crate) const BLOCK: usize = 64;
pub(crate) trait Piece: Clone {
    fn width(&self) -> usize;
    type Breaks: Default;
    fn breaks(_: &[Self]) -> Self::Breaks {
        Self::Breaks::default()
    }
}
type T<L> = Arc<Tree<L>>;
pub(super) type Seq<L> = Option<T<L>>;
pub(super) struct Tree<L: Piece> {
    pub count: usize,
    pub width: usize,
    pub height: u8,
    breaks: L::Breaks,
    data: Data<L>,
}
enum Data<L: Piece> {
    Leaf(Box<[L]>),
    Pair(T<L>, T<L>),
}
fn leaf<L: Piece>(items: Box<[L]>) -> T<L> {
    Arc::new(Tree {
        count: items.len(),
        width: items.iter().map(Piece::width).sum(),
        height: 1,
        breaks: L::breaks(&items),
        data: Data::Leaf(items),
    })
}
fn pair<L: Piece>(a: T<L>, b: T<L>) -> T<L> {
    Arc::new(Tree {
        count: a.count + b.count,
        width: a.width + b.width,
        height: 1 + a.height.max(b.height),
        breaks: Default::default(),
        data: Data::Pair(a, b),
    })
}
fn children<L: Piece>(n: &T<L>) -> (T<L>, T<L>) {
    match &n.data {
        Data::Pair(a, b) => (a.clone(), b.clone()),
        _ => unreachable!(),
    }
}
fn balance<L: Piece>(a: T<L>, b: T<L>) -> T<L> {
    if a.height > b.height + 1 {
        let (x, y) = children(&a);
        if y.height > x.height {
            let (l, r) = children(&y);
            return pair(pair(x, l), pair(r, b));
        }
        return pair(x, pair(y, b));
    }
    if b.height > a.height + 1 {
        let (x, y) = children(&b);
        if x.height > y.height {
            let (l, r) = children(&x);
            return pair(pair(a, l), pair(r, y));
        }
        return pair(pair(a, x), y);
    }
    pair(a, b)
}
fn concat<L: Piece>(a: T<L>, b: T<L>) -> T<L> {
    if a.count + b.count <= BLOCK
        && let (Data::Leaf(x), Data::Leaf(y)) = (&a.data, &b.data)
    {
        return leaf(x.iter().chain(y).cloned().collect());
    }
    if a.height > b.height + 1 {
        let (x, y) = children(&a);
        return balance(x, concat(y, b));
    }
    if b.height > a.height + 1 {
        let (x, y) = children(&b);
        return balance(concat(a, x), y);
    }
    pair(a, b)
}
pub(super) fn join<L: Piece>(a: Seq<L>, b: Seq<L>) -> Seq<L> {
    match (a, b) {
        (Some(a), Some(b)) => Some(concat(a, b)),
        (a, None) => a,
        (None, b) => b,
    }
}
pub fn len<L: Piece>(s: &Seq<L>) -> usize {
    s.as_ref().map_or(0, |t| t.count)
}
pub fn width<L: Piece>(s: &Seq<L>) -> usize {
    s.as_ref().map_or(0, |t| t.width)
}
pub fn split<L: Piece>(root: Seq<L>, n: usize) -> (Seq<L>, Seq<L>) {
    if n == 0 {
        return (None, root);
    }
    let t = root.unwrap();
    if n == t.count {
        return (Some(t), None);
    }
    match &t.data {
        Data::Leaf(v) => (Some(leaf(v[..n].into())), Some(leaf(v[n..].into()))),
        Data::Pair(a, b) if n == a.count => (Some(a.clone()), Some(b.clone())),
        Data::Pair(a, b) if n < a.count => {
            let (l, r) = split(Some(a.clone()), n);
            (l, join(r, Some(b.clone())))
        }
        Data::Pair(a, b) => {
            let (l, r) = split(Some(b.clone()), n - a.count);
            (join(Some(a.clone()), l), r)
        }
    }
}
pub fn bulk<L: Piece>(rows: &[L]) -> Seq<L> {
    match rows.len() {
        0 => None,
        1..=BLOCK => Some(leaf(rows.into())),
        n => Some(pair(
            bulk(&rows[..n / 2]).unwrap(),
            bulk(&rows[n / 2..]).unwrap(),
        )),
    }
}
pub fn replace<L: Piece>(t: &T<L>, i: usize, v: L) -> T<L> {
    match &t.data {
        Data::Leaf(rows) => {
            let mut next = rows.clone();
            next[i] = v;
            leaf(next)
        }
        Data::Pair(a, b) if i < a.count => pair(replace(a, i, v), b.clone()),
        Data::Pair(a, b) => pair(a.clone(), replace(b, i - a.count, v)),
    }
}
pub fn at<L: Piece>(mut tree: &T<L>, mut n: usize) -> (usize, &L) {
    let mut start = 0;
    loop {
        match &tree.data {
            Data::Leaf(rows) => {
                return (
                    start + rows[..n].iter().map(Piece::width).sum::<usize>(),
                    &rows[n],
                );
            }
            Data::Pair(a, b) => {
                if n < a.count {
                    tree = a
                } else {
                    start += a.width;
                    n -= a.count;
                    tree = b
                }
            }
        }
    }
}
pub fn locate<L: Piece>(mut tree: &T<L>, mut pos: usize) -> usize {
    let mut i = 0;
    loop {
        match &tree.data {
            Data::Pair(a, b) => {
                if pos < a.width {
                    tree = a
                } else {
                    pos -= a.width;
                    i += a.count;
                    tree = b
                }
            }
            Data::Leaf(rows) => {
                for row in rows {
                    if pos < row.width() {
                        return i;
                    }
                    pos -= row.width();
                    i += 1
                }
                return i;
            }
        }
    }
}
#[cfg(test)]
pub fn leaves<L: Piece>(s: &Seq<L>, out: &mut Vec<usize>) {
    if let Some(t) = s {
        match &t.data {
            Data::Leaf(v) => {
                assert!(!v.is_empty() && v.len() <= BLOCK);
                out.push(Arc::as_ptr(t) as usize)
            }
            Data::Pair(a, b) => {
                assert!(a.height.abs_diff(b.height) <= 1);
                leaves(&Some(a.clone()), out);
                leaves(&Some(b.clone()), out)
            }
        }
    }
}

/// Sequential visits avoid repeated indexed lookups for a complete subtree.
pub(super) fn visit<L: Piece>(seq: &Seq<L>, f: &mut impl FnMut(&L)) {
    fn walk<L: Piece>(tree: &Tree<L>, f: &mut impl FnMut(&L)) {
        match &tree.data {
            Data::Leaf(items) => items.iter().for_each(f),
            Data::Pair(a, b) => {
                walk(a, f);
                walk(b, f)
            }
        }
    }
    if let Some(t) = seq {
        walk(t, f)
    }
}

/// Stream just the requested range of a measured sequence. Empty pieces
/// (including recovery markers) have no backing characters.
pub(super) fn visit_range<L: Piece>(
    s: &Seq<L>,
    r: std::ops::Range<usize>,
    f: &mut impl FnMut(&L, std::ops::Range<usize>),
) {
    fn walk<L: Piece>(
        t: &Tree<L>,
        mut start: usize,
        mut end: usize,
        f: &mut impl FnMut(&L, std::ops::Range<usize>),
    ) {
        match &t.data {
            Data::Pair(a, b) => {
                if start < a.width {
                    walk(a, start, end.min(a.width), f)
                }
                if end > a.width {
                    walk(b, start.saturating_sub(a.width), end - a.width, f)
                }
            }
            Data::Leaf(items) => {
                for item in items {
                    let width = item.width();
                    if start < width {
                        f(item, start..end.min(width))
                    }
                    if end <= width {
                        break;
                    }
                    start = start.saturating_sub(width);
                    end -= width;
                }
            }
        }
    }
    if !r.is_empty()
        && let Some(t) = s
    {
        walk(t, r.start, r.end, f)
    }
}

#[cfg(test)]
thread_local! {
    /// Blocks and pieces [`visit_touching`] has looked at.
    pub static LOOKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Visit the pieces that overlap a range or touch either end, with where each
/// starts. Unlike [`visit_range`], this finds empty pieces.
pub(super) fn visit_touching<L: Piece>(
    seq: &Seq<L>,
    start: usize,
    r: &std::ops::Range<usize>,
    f: &mut impl FnMut(&L, usize),
) {
    fn walk<L: Piece>(
        t: &Tree<L>,
        mut start: usize,
        r: &std::ops::Range<usize>,
        f: &mut impl FnMut(&L, usize),
    ) {
        #[cfg(test)]
        LOOKED.set(LOOKED.get() + 1);
        if start > r.end || start + t.width < r.start {
            return;
        }
        match &t.data {
            Data::Pair(a, b) => {
                walk(a, start, r, f);
                walk(b, start + a.width, r, f)
            }
            Data::Leaf(items) => {
                for item in items {
                    #[cfg(test)]
                    LOOKED.set(LOOKED.get() + 1);
                    if start > r.end {
                        break;
                    }
                    let end = start + item.width();
                    if end >= r.start {
                        f(item, start)
                    }
                    start = end
                }
            }
        }
    }
    if let Some(t) = seq {
        walk(t, start, r, f)
    }
}

/// Move children into new sequence leaves without a clone and drop per token.
pub(super) fn drain_tail<L: Piece>(v: &mut Vec<L>, start: usize) -> Seq<L> {
    fn build<L: Piece>(items: &mut impl Iterator<Item = L>, n: usize) -> Seq<L> {
        match n {
            0 => None,
            1..=BLOCK => Some(leaf(items.take(n).collect())),
            _ => Some(pair(
                build(items, n / 2).unwrap(),
                build(items, n - n / 2).unwrap(),
            )),
        }
    }
    let n = v.len() - start;
    build(&mut v.drain(start..), n)
}

/// A coherent leaf needs one copy even when it covers many physical lines.
/// Each bit marks the end of a contiguous span. Skip to the next span in O(1).
pub(super) fn visit_lines<L: crate::Language>(
    seq: &Seq<Arc<crate::Line<L>>>,
    r: std::ops::Range<usize>,
    f: &mut dyn FnMut(&[u16]),
) {
    fn walk<L: crate::Language>(
        t: &Tree<Arc<crate::Line<L>>>,
        mut a: usize,
        mut b: usize,
        f: &mut dyn FnMut(&[u16]),
    ) {
        match &t.data {
            Data::Pair(l, r) => {
                if a < l.width {
                    walk(l, a, b.min(l.width), f)
                }
                if b > l.width {
                    walk(r, a.saturating_sub(l.width), b - l.width, f)
                }
            }
            Data::Leaf(v) if t.breaks == 0 => {
                let first = &v[0].source;
                let p = first.start as usize;
                f(&first.page.get().unwrap()[p + a..p + b])
            }
            Data::Leaf(v) => {
                let mut mask = t.breaks;
                let mut i = 0;
                loop {
                    let j = (mask.trailing_zeros() as usize).min(v.len() - 1);
                    let first = &v[i].source;
                    let last = &v[j].source;
                    let p = first.start as usize;
                    let n = last.start as usize + last.len() - p;
                    if a < n {
                        f(&first.page.get().unwrap()[p + a..p + b.min(n)])
                    }
                    if b <= n {
                        break;
                    }
                    a = a.saturating_sub(n);
                    b -= n;
                    i = j + 1;
                    mask &= mask - 1;
                }
            }
        }
    }
    if !r.is_empty()
        && let Some(t) = seq
    {
        walk(t, r.start, r.end, f)
    }
}
