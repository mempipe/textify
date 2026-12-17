//! A persistent UTF-16 rope. ASCII leaves hold one byte per unit.
//! Branches cache lengths and LF counts, including surrogate seam correction.
use std::{ops::Range, sync::Arc};

#[path = "index.rs"]
mod index;

/// Immutable lossless backing for the editor's sparse coordinate index.
/// A source may be held independently from its parent snapshot.
pub trait TextSource: Send + Sync + 'static {
    fn visit(&self, r: Range<usize>, f: &mut dyn FnMut(&[u16]));
    fn copy_range(&self, r: Range<usize>, out: &mut Vec<u16>) {
        self.visit(r, &mut |v| out.extend_from_slice(v))
    }
    fn edited(&self, r: Range<usize>, s: &[u16]) -> Option<Arc<dyn TextSource>>;
}
const CAP: usize = 1024;
fn hi(c: u16) -> bool {
    (0xd800..0xdc00).contains(&c)
}
fn lo(c: u16) -> bool {
    (0xdc00..0xe000).contains(&c)
}
#[derive(Clone, Copy, Default)]
struct Size {
    units: usize,
    bytes: usize,
    lf: usize,
    first: u16,
    last: u16,
}
impl Size {
    fn plus(self, b: Size) -> Size {
        if self.units == 0 {
            return b;
        }
        if b.units == 0 {
            return self;
        }
        Size {
            units: self.units + b.units,
            lf: self.lf + b.lf,
            first: self.first,
            last: b.last,
            bytes: self.bytes + b.bytes - if hi(self.last) && lo(b.first) { 2 } else { 0 },
        }
    }
}
/// Borrowed contiguous input for consumers that can stream the rope.
#[derive(Clone, Copy, Debug)]
pub enum Chunk<'a> {
    Ascii(&'a [u8]),
    Utf16(&'a [u16]),
}
impl Chunk<'_> {
    fn size(self) -> Size {
        match self {
            Self::Ascii(x) => Size {
                units: x.len(),
                bytes: x.len(),
                lf: x.iter().map(|&v| usize::from(v == 10)).sum(),
                first: x.first().copied().unwrap_or(0) as u16,
                last: x.last().copied().unwrap_or(0) as u16,
            },
            Self::Utf16(x) => {
                let mut s = Size {
                    units: x.len(),
                    first: x.first().copied().unwrap_or(0),
                    ..Size::default()
                };
                for &c in x {
                    s.bytes += if c < 128 {
                        1
                    } else if c < 2048 {
                        2
                    } else if lo(c) && hi(s.last) {
                        1
                    } else {
                        3
                    };
                    s.lf += usize::from(c == 10);
                    s.last = c
                }
                s
            }
        }
    }
    fn cut(self, r: Range<usize>) -> Self {
        match self {
            Self::Ascii(v) => Self::Ascii(&v[r]),
            Self::Utf16(v) => Self::Utf16(&v[r]),
        }
    }
    pub fn append_to(self, out: &mut Vec<u16>) {
        match self {
            Self::Ascii(x) => out.extend(x.iter().copied().map(u16::from)),
            Self::Utf16(x) => out.extend_from_slice(x),
        }
    }
}
type Tree = Arc<Node>;
type Root = Option<Tree>;
enum Data {
    Pair(Tree, Tree),
    Ascii(Box<[u8]>),
    Wide(Box<[u16]>),
    Index(Box<[u16]>),
}
struct Node {
    size: Size,
    height: u8,
    data: Data,
}
impl Node {
    fn chunk(&self) -> Chunk<'_> {
        match &self.data {
            Data::Ascii(x) => Chunk::Ascii(x),
            Data::Wide(x) => Chunk::Utf16(x),
            _ => unreachable!(),
        }
    }
    fn kids(&self) -> (&Tree, &Tree) {
        match &self.data {
            Data::Pair(a, b) => (a, b),
            _ => unreachable!(),
        }
    }
    fn visit(&self, r: Range<usize>, f: &mut impl FnMut(Chunk<'_>)) {
        if r.is_empty() {
            return;
        }
        if let Data::Pair(a, b) = &self.data {
            let n = a.size.units;
            if r.start < n {
                a.visit(r.start..r.end.min(n), f)
            }
            if r.end > n {
                b.visit(r.start.saturating_sub(n)..r.end - n, f)
            }
        } else {
            f(self.chunk().cut(r))
        }
    }
}
fn ascii(x: Box<[u8]>) -> Tree {
    Arc::new(Node {
        size: Chunk::Ascii(&x).size(),
        height: 1,
        data: Data::Ascii(x),
    })
}
fn leaf(x: &[u16]) -> Tree {
    debug_assert!(!x.is_empty() && x.len() <= CAP);
    if x.iter().fold(0, |a, b| a | b) < 128 {
        return ascii(x.iter().map(|&c| c as u8).collect());
    }
    Arc::new(Node {
        size: Chunk::Utf16(x).size(),
        height: 1,
        data: Data::Wide(x.into()),
    })
}
fn pair(a: Tree, b: Tree) -> Tree {
    Arc::new(Node {
        size: a.size.plus(b.size),
        height: 1 + a.height.max(b.height),
        data: Data::Pair(a, b),
    })
}
fn bulk(x: &[u16]) -> Root {
    // Leave space for typing in each leaf without rounding the leaf count
    // up to a power of two.
    fn build(x: &[u16], count: usize) -> Tree {
        if count == 1 {
            return leaf(x);
        }
        let left = count / 2;
        let mid = (x.len() / count) * left + (x.len() % count).min(left);
        pair(build(&x[..mid], left), build(&x[mid..], count - left))
    }
    if x.is_empty() {
        return None;
    }
    Some(build(x, x.len().div_ceil(CAP - 64)))
}
fn balance(a: Tree, b: Tree) -> Tree {
    if a.height > b.height + 1 {
        let (l, r) = a.kids();
        if r.height > l.height {
            let (x, y) = r.kids();
            return pair(pair(l.clone(), x.clone()), pair(y.clone(), b));
        }
        return pair(l.clone(), pair(r.clone(), b));
    }
    if b.height > a.height + 1 {
        let (l, r) = b.kids();
        if l.height > r.height {
            let (x, y) = l.kids();
            return pair(pair(a, x.clone()), pair(y.clone(), r.clone()));
        }
        return pair(pair(a, l.clone()), r.clone());
    }
    pair(a, b)
}
fn join(a: Root, b: Root) -> Root {
    let (a, b) = match (a, b) {
        (Some(a), Some(b)) => (a, b),
        (a, None) => return a,
        (None, b) => return b,
    };
    if a.height > b.height + 1 {
        let (l, r) = a.kids();
        return Some(balance(l.clone(), join(Some(r.clone()), Some(b)).unwrap()));
    }
    if b.height > a.height + 1 {
        let (l, r) = b.kids();
        return Some(balance(join(Some(a), Some(l.clone())).unwrap(), r.clone()));
    }
    if let (Data::Index(x), Data::Index(y)) = (&a.data, &b.data) {
        let n = a.size.units + b.size.units;
        if n <= 4096 && x.len() + y.len() <= 128 {
            return Some(index::combine(x, y, a.size.units, n));
        }
    } else if a.height == 1 && b.height == 1 && a.size.units + b.size.units <= CAP {
        let mut x = Vec::with_capacity(a.size.units + b.size.units);
        a.chunk().append_to(&mut x);
        b.chunk().append_to(&mut x);
        return Some(leaf(&x));
    }
    Some(pair(a, b))
}
fn splice(t: &Tree, r: Range<usize>, s: &[u16]) -> Root {
    if r.len() == t.size.units {
        return bulk(s);
    }
    if let Data::Pair(a, b) = &t.data {
        let n = a.size.units;
        if r.end <= n {
            return join(splice(a, r, s), Some(b.clone()));
        }
        if r.start >= n {
            return join(Some(a.clone()), splice(b, r.start - n..r.end - n, s));
        }
        return join(splice(a, r.start..n, s), splice(b, 0..r.end - n, &[]));
    }
    let n = t.size.units - r.len() + s.len();
    if n <= CAP
        && let Data::Ascii(x) = &t.data
        && s.iter().all(|&c| c < 128)
    {
        let mut v = Vec::with_capacity(n);
        v.extend_from_slice(&x[..r.start]);
        v.extend(s.iter().map(|&c| c as u8));
        v.extend_from_slice(&x[r.end..]);
        let lf = t.size.lf - x[r].iter().filter(|&&c| c == 10).count()
            + s.iter().filter(|&&c| c == 10).count();
        let size = Size {
            units: n,
            bytes: n,
            lf,
            first: v[0] as u16,
            last: v[n - 1] as u16,
        };
        return Some(Arc::new(Node {
            size,
            height: 1,
            data: Data::Ascii(v.into_boxed_slice()),
        }));
    }
    let mut v = Vec::with_capacity(n);
    t.chunk().cut(0..r.start).append_to(&mut v);
    v.extend_from_slice(s);
    t.chunk().cut(r.end..t.size.units).append_to(&mut v);
    if n <= CAP {
        // Include a unit on each side for pairs split or joined at a splice.
        // UTF-8 contributions outside this interval are unchanged.
        let from = r.start.saturating_sub(1);
        let right = usize::from(r.end < t.size.units);
        let old = t.chunk().cut(from..r.end + right).size();
        let new = Chunk::Utf16(&v[from..r.start + s.len() + right]).size();
        let bytes = t.size.bytes + new.bytes - old.bytes;
        if bytes == n {
            return Some(leaf(&v));
        }
        let size = Size {
            units: n,
            bytes,
            lf: t.size.lf + new.lf - old.lf,
            first: v[0],
            last: v[n - 1],
        };
        return Some(Arc::new(Node {
            size,
            height: 1,
            data: Data::Wide(v.into_boxed_slice()),
        }));
    }
    bulk(&v)
}
#[derive(Clone, Default)]
pub struct Buffer(Root, Option<Arc<dyn TextSource>>);
impl Buffer {
    pub fn new(x: &[u16]) -> Self {
        Self(bulk(x), None)
    }
    pub(crate) fn shared(x: &[u16], source: Arc<dyn TextSource>) -> Self {
        Self(index::bulk(x), Some(source))
    }
    pub fn is_shared(&self) -> bool {
        self.1.is_some()
    }
    pub(crate) fn reindex(&self, r: Range<usize>, s: &[u16], source: Arc<dyn TextSource>) -> Self {
        debug_assert!(self.is_shared());
        Self(
            match &self.0 {
                None => index::bulk(s),
                Some(t) => index::splice(t, r, s),
            },
            Some(source),
        )
    }
    fn size(&self) -> Size {
        self.0.as_ref().map_or(Size::default(), |t| t.size)
    }
    pub fn len(&self) -> usize {
        self.size().units
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }
    pub fn line_count(&self) -> usize {
        self.size().lf + 1
    }
    pub fn byte_len(&self) -> usize {
        self.size().bytes
    }
    pub fn edit(&self, r: Range<usize>, s: &[u16]) -> Option<Self> {
        if r.start > r.end || r.end > self.len() {
            return None;
        }
        if let Some(source) = &self.1 {
            let next = source.edited(r.clone(), s)?;
            return Some(self.reindex(r, s, next));
        }
        Some(Self(
            match &self.0 {
                None => bulk(s),
                Some(t) => splice(t, r, s),
            },
            None,
        ))
    }
    pub fn chunks(&self, r: Range<usize>, mut f: impl FnMut(Chunk<'_>)) -> Option<()> {
        if r.start > r.end || r.end > self.len() {
            return None;
        }
        if let Some(source) = &self.1 {
            source.visit(r, &mut |s| f(Chunk::Utf16(s)))
        } else if let Some(t) = &self.0 {
            t.visit(r, &mut f)
        }
        Some(())
    }
    pub fn slice(&self, r: Range<usize>) -> Option<Vec<u16>> {
        if r.start > r.end || r.end > self.len() {
            return None;
        }
        let mut v = Vec::new();
        self.read_into(r, &mut v)?;
        Some(v)
    }
    /// Reuse caller-owned scratch space. Invalid requests leave it untouched.
    pub fn read_into(&self, r: Range<usize>, out: &mut Vec<u16>) -> Option<()> {
        if r.start > r.end || r.end > self.len() {
            return None;
        }
        out.clear();
        out.reserve_exact(r.len());
        if let Some(owner) = &self.1 {
            owner.copy_range(r, out)
        } else {
            self.chunks(r, |x| x.append_to(out))?
        }
        Some(())
    }
    pub fn unit(&self, at: usize) -> Option<u16> {
        if at >= self.len() {
            return None;
        }
        let mut t = self.0.as_ref()?;
        if let Some(source) = &self.1 {
            let mut unit = None;
            source.visit(at..at + 1, &mut |s| unit = s.first().copied());
            return unit;
        }
        let mut p = at;
        while let Data::Pair(a, b) = &t.data {
            if p < a.size.units {
                t = a
            } else {
                p -= a.size.units;
                t = b
            }
        }
        Some(match t.chunk() {
            Chunk::Ascii(x) => x[p] as u16,
            Chunk::Utf16(x) => x[p],
        })
    }
    fn prefix(&self, mut p: usize) -> Size {
        if p == 0 {
            return Size::default();
        }
        if p == self.len() {
            return self.size();
        }
        let mut t = self.0.as_ref().unwrap();
        let mut s = Size::default();
        while let Data::Pair(a, b) = &t.data {
            if p < a.size.units {
                t = a
            } else {
                p -= a.size.units;
                s = s.plus(a.size);
                t = b
            }
        }
        if let Data::Index(v) = &t.data {
            s.plus(index::summary(v, p))
        } else {
            s.plus(t.chunk().cut(0..p).size())
        }
    }
    /// LF and CRLF use a single line break after LF. Columns are UTF-16 units.
    pub fn line_start(&self, mut line: usize) -> Option<usize> {
        if line == 0 {
            return Some(0);
        }
        if line >= self.line_count() {
            return None;
        }
        let mut t = self.0.as_ref()?;
        let mut pos = 0;
        while let Data::Pair(a, b) = &t.data {
            if line <= a.size.lf {
                t = a
            } else {
                line -= a.size.lf;
                pos += a.size.units;
                t = b
            }
        }
        if let Data::Index(v) = &t.data {
            return Some(pos + index::newline(v, line)? + 1);
        }
        let idx = match t.chunk() {
            Chunk::Ascii(x) => {
                x.iter()
                    .enumerate()
                    .filter(|(_, c)| **c == 10)
                    .nth(line - 1)?
                    .0
            }
            Chunk::Utf16(x) => {
                x.iter()
                    .enumerate()
                    .filter(|(_, c)| **c == 10)
                    .nth(line - 1)?
                    .0
            }
        };
        Some(pos + idx + 1)
    }
    pub fn line_col(&self, p: usize) -> Option<(usize, usize)> {
        if p > self.len() {
            return None;
        }
        let line = self.prefix(p).lf;
        Some((line, p - self.line_start(line)?))
    }
    pub fn offset(&self, line: usize, col: usize) -> Option<usize> {
        let p = self.line_start(line)?.checked_add(col)?;
        (p <= self.len() && self.line_start(line + 1).is_none_or(|next| p < next)).then_some(p)
    }
    /// UTF-8 uses U+FFFD for unpaired surrogates. Reject a split pair.
    pub fn to_byte(&self, p: usize) -> Option<usize> {
        if p > self.len() {
            return None;
        }
        if self.len() == self.byte_len() {
            return Some(p);
        }
        let s = self.prefix(p);
        if hi(s.last) && self.unit(p).is_some_and(lo) {
            return None;
        }
        Some(s.bytes)
    }
    pub fn to_utf16(&self, byte: usize) -> Option<usize> {
        if byte > self.byte_len() {
            return None;
        }
        if self.len() == self.byte_len() {
            return Some(byte);
        }
        if byte == self.byte_len() {
            return Some(self.len());
        }
        let mut t = self.0.as_ref()?;
        let mut prefix = Size::default();
        while let Data::Pair(a, b) = &t.data {
            let middle = prefix.plus(a.size);
            if byte < middle.bytes {
                t = a
            } else {
                prefix = middle;
                t = b
            }
        }
        if let Data::Index(v) = &t.data {
            return index::byte_to_offset(prefix, v, byte);
        }
        let mut at = prefix.units;
        match t.chunk() {
            Chunk::Ascii(_) => Some(at + byte - prefix.bytes),
            Chunk::Utf16(v) => {
                let mut prev = prefix.last;
                let mut bytes = prefix.bytes;
                for &c in v {
                    if bytes == byte {
                        return (!(hi(prev) && lo(c))).then_some(at);
                    }
                    bytes += if c < 128 {
                        1
                    } else if c < 2048 {
                        2
                    } else if lo(c) && hi(prev) {
                        1
                    } else {
                        3
                    };
                    if bytes > byte {
                        return None;
                    }
                    prev = c;
                    at += 1;
                }
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn inspect(t: &Tree) -> (usize, u8) {
        if let Data::Pair(a, b) = &t.data {
            let (na, ha) = inspect(a);
            let (nb, hb) = inspect(b);
            assert!(ha.abs_diff(hb) <= 1);
            assert_eq!(t.height, 1 + ha.max(hb));
            assert_eq!(t.size.units, na + nb)
        } else {
            assert!(t.size.units > 0 && t.size.units <= CAP);
            assert_eq!(t.height, 1);
        }
        (t.size.units, t.height)
    }
    #[test]
    fn rope_matches_flat_and_remains_balanced() {
        let mut seed = 23415343_u32;
        let mut random = |n: usize| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed as usize % n
        };
        let mut src = vec![97; 120_000];
        let mut b = Buffer::new(&src);
        for i in 0..12000 {
            let n = src.len();
            let from = random(n + 1);
            let size = if i % 50 == 0 { 4000 } else { 11 };
            let to = (from + random(size)).min(n);
            let insert: Vec<u16> = (0..random(size))
                .map(|_| [97, 10, 0xd83d, 0xde42, 0xd800, 0xdfff, 0x4e00, 129, 65535][random(9)])
                .collect();
            let prior = b.clone();
            b = b.edit(from..to, &insert).unwrap();
            assert_eq!(prior.slice(from..to).unwrap(), src[from..to]);
            src.splice(from..to, insert);
            if let Some(t) = &b.0 {
                inspect(t);
            }
            assert_eq!(b.len(), src.len());
            if i % 100 == 0 || i == 11999 {
                assert_eq!(b.slice(0..b.len()).unwrap(), src);
                assert_eq!(b.byte_len(), String::from_utf16_lossy(&src).len());
                assert_eq!(b.line_count(), src.iter().filter(|&&c| c == 10).count() + 1);
            }
        }
    }
    #[test]
    fn split_surrogate_at_leaf_boundary() {
        let mut s = vec![97; 1920];
        s[959] = 0xd83d;
        s[960] = 0xde42;
        let b = Buffer::new(&s);
        assert_eq!(b.byte_len(), 1922);
        assert_eq!(b.to_byte(960), None);
        assert_eq!(b.to_byte(961), Some(963));
        for i in 960..963 {
            assert_eq!(b.to_utf16(i), None)
        }
        assert_eq!(b.to_utf16(963), Some(961));
        let split = b.edit(960..960, &[10]).unwrap();
        assert_eq!(split.byte_len(), 1925);
        assert_eq!(split.line_start(1), Some(961));
        assert_eq!(split.edit(960..961, &[]).unwrap().byte_len(), 1922)
    }
}
