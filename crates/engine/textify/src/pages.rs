//! A persistent read index over the same allocations that back the syntax.
//! Page boundaries are always token/line boundaries, never guessed from bytes.
use std::{
    fmt,
    ops::{Deref, Range},
    sync::{Arc, OnceLock},
};

const TARGET: usize = 8192;
const LARGE: u16 = u16::MAX;
pub(crate) type Page = Arc<OnceLock<Box<[u16]>>>;

/// A shared UTF-16 source span. Very large tokens/lines own a dedicated page.
#[derive(Clone)]
pub struct Text {
    pub(crate) page: Page,
    pub(crate) start: u16,
    pub(crate) size: u16,
}
impl Text {
    pub fn len(&self) -> usize {
        width(&self.page, self.size)
    }
    pub fn is_empty(&self) -> bool {
        self.size == 0
    }
    pub fn into_vec(self) -> Vec<u16> {
        self.to_vec()
    }
    fn cut(&self, start: usize, end: usize) -> Self {
        debug_assert!(start < end && end <= self.len());
        // Individual oversize tokens cannot be split by a grammar restart.
        assert!(self.size != LARGE);
        Self {
            page: self.page.clone(),
            start: self.start + start as u16,
            size: (end - start) as u16,
        }
    }
}
impl Deref for Text {
    type Target = [u16];
    fn deref(&self) -> &Self::Target {
        slice(&self.page, self.start, self.size)
    }
}
impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.deref().fmt(f)
    }
}
impl PartialEq for Text {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}
impl Eq for Text {}
impl AsRef<[u16]> for Text {
    fn as_ref(&self) -> &[u16] {
        self
    }
}
#[inline]
pub(crate) fn width(page: &Page, n: u16) -> usize {
    if n == LARGE {
        page.get().unwrap().len()
    } else {
        n as usize
    }
}
#[inline]
pub(crate) fn slice(page: &Page, start: u16, n: u16) -> &[u16] {
    let x = page.get().expect("published page");
    if n == LARGE {
        x
    } else {
        &x[start as usize..start as usize + n as usize]
    }
}

/// One page is staged while the parser chooses boundaries. The parser can
/// query widths while staging. Only sealed pages escape a successful parse.
pub(crate) struct Pack<'a> {
    input: &'a [u16],
    start: usize,
    pos: usize,
    current: Option<Page>,
    done: Vec<Text>,
}
impl<'a> Pack<'a> {
    pub fn new(input: &'a [u16]) -> Self {
        Self {
            input,
            start: 0,
            pos: 0,
            current: None,
            done: Vec::new(),
        }
    }
    fn seal(&mut self, record: bool) {
        if let Some(page) = self.current.take() {
            let size = self.pos - self.start;
            page.set(self.input[self.start..self.pos].into()).unwrap();
            if record && size != 0 {
                self.done.push(Text {
                    page,
                    start: 0,
                    size: size.min(LARGE as usize) as u16,
                });
            }
            self.start = self.pos;
        }
    }
    #[inline]
    pub fn take(&mut self, n: usize) -> Text {
        if self.pos - self.start + n > TARGET {
            self.seal(true)
        }
        let offset = self.pos - self.start;
        self.pos += n;
        let page = self
            .current
            .get_or_insert_with(|| Arc::new(OnceLock::new()))
            .clone();
        if n >= LARGE as usize {
            self.seal(true)
        }
        Text {
            page,
            start: offset as u16,
            size: n.min(LARGE as usize) as u16,
        }
    }
    pub fn finish_lines(mut self) {
        assert_eq!(self.pos, self.input.len());
        self.seal(false);
    }
    pub fn finish(mut self) -> Runs {
        if self.done.is_empty()
            && self.pos != 0
            && self.pos == self.input.len()
            && let Some(page) = self.current.take()
        {
            page.set(self.input.into()).unwrap();
            return Span(Text {
                page,
                start: 0,
                size: self.pos as u16,
            });
        }

        assert_eq!(self.pos, self.input.len());
        self.seal(true);
        Runs::build(&self.done)
    }
}

#[derive(Clone, Default)]
pub(crate) enum Runs {
    #[default]
    Empty,
    Span(Text),
    Pair(Arc<Branch>),
}
pub(crate) struct Branch {
    left: Runs,
    right: Runs,
    units: usize,
    height: u8,
}
use Runs::*;
impl Runs {
    fn build(v: &[Text]) -> Self {
        match v {
            [] => Empty,
            [a] => Span(a.clone()),
            _ => {
                let (l, r) = v.split_at(v.len() / 2);
                Self::pair(Self::build(l), Self::build(r))
            }
        }
    }
    pub fn len(&self) -> usize {
        match self {
            Empty => 0,
            Span(t) => t.len(),
            Pair(t) => t.units,
        }
    }
    fn height(&self) -> u8 {
        match self {
            Empty => 0,
            Span(_) => 1,
            Pair(t) => t.height,
        }
    }
    fn kids(&self) -> (&Runs, &Runs) {
        let Pair(n) = self else { unreachable!() };
        (&n.left, &n.right)
    }
    fn pair(a: Self, b: Self) -> Self {
        Pair(Arc::new(Branch {
            height: 1 + a.height().max(b.height()),
            units: a.len() + b.len(),
            left: a,
            right: b,
        }))
    }
    fn balance(a: Self, b: Self) -> Self {
        if a.height() > b.height() + 1 {
            let (l, r) = a.kids();
            if r.height() > l.height() {
                let (x, y) = r.kids();
                return Self::pair(Self::pair(l.clone(), x.clone()), Self::pair(y.clone(), b));
            }
            return Self::pair(l.clone(), Self::pair(r.clone(), b));
        }
        if b.height() > a.height() + 1 {
            let (l, r) = b.kids();
            if l.height() > r.height() {
                let (x, y) = l.kids();
                return Self::pair(Self::pair(a, x.clone()), Self::pair(y.clone(), r.clone()));
            }
            return Self::pair(Self::pair(a, l.clone()), r.clone());
        }
        Self::pair(a, b)
    }
    fn join(a: Self, b: Self) -> Self {
        if matches!(a, Empty) {
            return b;
        }
        if matches!(b, Empty) {
            return a;
        }
        if a.height() > b.height() + 1 {
            let (l, r) = a.kids();
            return Self::balance(l.clone(), Self::join(r.clone(), b));
        }
        if b.height() > a.height() + 1 {
            let (l, r) = b.kids();
            return Self::balance(Self::join(a, l.clone()), r.clone());
        }
        Self::pair(a, b)
    }
    /// Replace precisely the region emitted by the parser. Unaffected runs
    /// continue to refer to the old immutable pages, including cut edges.
    pub fn splice(&self, r: Range<usize>, insert: Self) -> Self {
        if r.len() == self.len() {
            return insert;
        }
        if r.is_empty() {
            if matches!(insert, Empty) {
                return self.clone();
            }
            if r.start == 0 {
                return Self::join(insert, self.clone());
            }
            if r.start == self.len() {
                return Self::join(self.clone(), insert);
            }
        }
        match self {
            Empty => unreachable!(),
            Span(t) => {
                let left = if r.start > 0 {
                    Span(t.cut(0, r.start))
                } else {
                    Empty
                };
                let right = if r.end < t.len() {
                    Span(t.cut(r.end, t.len()))
                } else {
                    Empty
                };
                Self::join(Self::join(left, insert), right)
            }
            Pair(p) => {
                let n = p.left.len();
                if r.end <= n {
                    Self::join(p.left.splice(r, insert), p.right.clone())
                } else if r.start >= n {
                    Self::join(
                        p.left.clone(),
                        p.right.splice(r.start - n..r.end - n, insert),
                    )
                } else {
                    Self::join(
                        p.left.splice(r.start..n, insert),
                        p.right.splice(0..r.end - n, Empty),
                    )
                }
            }
        }
    }
    pub fn visit(&self, r: Range<usize>, f: &mut dyn FnMut(&[u16])) -> Option<()> {
        if r.start > r.end || r.end > self.len() {
            return None;
        }
        if !r.is_empty() {
            self.walk(r.start, r.end, f)
        }
        Some(())
    }
    fn walk(&self, start: usize, end: usize, f: &mut dyn FnMut(&[u16])) {
        match self {
            Span(t) => f(&t[start..end]),
            Pair(p) => {
                let n = p.left.len();
                if start < n {
                    p.left.walk(start, end.min(n), f)
                }
                if end > n {
                    p.right.walk(start.saturating_sub(n), end - n, f)
                }
            }
            Empty => {}
        }
    }
}
