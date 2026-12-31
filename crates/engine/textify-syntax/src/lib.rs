//! Persistent syntax snapshots. Public coordinates and token widths are UTF-16 units.
//!
//! # Errors in line languages
//!
//! A line language reports errors as tokens whose kind is an error, by
//! [`TokenKind::is_error`]. [`Document::diagnostics`] lists them.
//!
//! - Missing syntax is a token with no width, from [`TokenSink::missing`].
//!   Unexpected text is an error token with a width, from [`TokenSink::emit`].
//! - The line keeps its own kind, so a line with a missing part is still
//!   recognized.
//! - Errors come from the lexer, which reads each line alone. So an error can
//!   depend only on the line and the lexer's state before it.
//! - [`Lexer::end`] can report one additional error at the document width.
//!   It belongs to the snapshot and has no token in the tree. A host can
//!   emit it as a missing token where it closes an embedded language.
//! - More than 1024 missing tokens in a row stop the parse with a panic. Bound
//!   the missing tokens any input can produce, for example by capping nesting.
//! - A language that embeds another passes the guest's missing tokens on with
//!   `missing`, because `emit` drops a token with no width. Its kinds for the
//!   guest's tokens must forward `is_error`.
use std::{
    ops::Range,
    sync::{Arc, Mutex},
};
mod pages;
use pages::Pack;
pub use pages::Text;
mod sequence;
use sequence::{Piece, Seq, at, bulk, join, len, locate, replace, split, width};
mod tree;
pub use tree::{Green, Red};
mod packed;
use packed::Cache;
pub use packed::Layout;
mod language;
pub use language::*;
pub use tree::{ElementKind, Kind};
pub struct Line<L: Language> {
    pub source: Text,
    pub tokens: Arc<Layout<L::Token>>,
    pub syntax: Syntax<L::Syntax>,
    language: L,
    before: LexState<L>,
    after: LexState<L>,
}
impl<L: Language> Line<L> {
    pub(crate) fn place(&self) -> Place {
        self.language.place(&self.syntax, &self.before, &self.after)
    }
    fn group(&self, index: usize) -> Option<Group<L::Syntax>> {
        self.language.group(self, index)
    }
    fn joins(&self) -> bool {
        self.language.joins(&self.syntax)
    }
    fn settled(&self, last: Option<&Self>) -> Syntax<L::Syntax> {
        self.language.settle(self.syntax, last.map(|l| &l.syntax))
    }
    /// The branches at this level and deeper end before this line.
    fn level(&self) -> Option<usize> {
        match self.place() {
            Place::Stays => None,
            Place::Opens(level) | Place::Ends(level) => Some(level),
        }
    }
    pub fn before(&self) -> &LexState<L> {
        &self.before
    }
    pub fn after(&self) -> &LexState<L> {
        &self.after
    }
}
impl<L: Language> Line<L> {
    fn with(&self, syntax: Syntax<L::Syntax>) -> Self {
        Self {
            source: self.source.clone(),
            tokens: self.tokens.clone(),
            syntax,
            language: self.language,
            before: self.before.clone(),
            after: self.after.clone(),
        }
    }
}
impl<L: Language> Piece for Arc<Line<L>> {
    type Breaks = u64;
    fn breaks(rows: &[Self]) -> u64 {
        const {
            assert!(sequence::BLOCK <= 64);
        }
        let mut mask = 0;
        for (i, w) in rows.windows(2).enumerate() {
            let (a, b) = (&w[0].source, &w[1].source);
            let adjacent =
                Arc::ptr_eq(&a.page, &b.page) && a.start as usize + a.len() == b.start as usize;
            mask |= u64::from(!adjacent) << i;
        }
        mask
    }
    fn width(&self) -> usize {
        self.source.len()
    }
}
pub struct Document<L: Language> {
    language: L,
    root: Seq<Arc<Line<L>>>,
    /// How many lines [mark](Lexer::marks).
    marked: usize,
    green: Green<L>,
    cache: Arc<Mutex<Cache<L::Token>>>,
    pub rebuilt: usize,
    pub suffix: usize,
    /// What the last edit parsed again, as a range of this text. An element that
    /// doesn't touch it is as before, though what encloses it can differ.
    pub changed: std::ops::Range<usize>,
}
fn opening<L: Lexer>(lexer: L, first: &[u16], marked: usize) -> L::State {
    lexer.start(first, marked > usize::from(lexer.marks(first)))
}
fn scan<L: Language>(
    lang: L,
    (line, source): (&[u16], Text),
    state: &mut LexState<L>,
    cache: &mut Cache<L::Token>,
    temp: &mut TokenSink<L::Token>,
) -> Arc<Line<L>> {
    temp.clear();
    let before = state.clone();
    lang.lexer().lex(line, state, temp);
    Arc::new(Line {
        source,
        tokens: cache.pack(line, temp.tokens()),
        syntax: lang.parse(line, temp.tokens()),
        language: lang,
        before,
        after: state.clone(),
    })
}
/// Tell the first line of each block how the block ends. `more` is the line that
/// ends the last one, if that isn't among these.
fn settle<L: Language>(lines: &mut [Arc<Line<L>>], more: Option<&Line<L>>) {
    if !L::BLOCKS {
        return;
    }
    let mut end = lines.len();
    for i in (0..lines.len()).rev() {
        if lines[i].joins() {
            continue;
        }
        let last = if end == lines.len() && more.is_some() {
            more
        } else {
            (i + 1 < end).then(|| &*lines[end - 1])
        };
        let syntax = lines[i].settled(last);
        if syntax != lines[i].syntax {
            let line = lines[i].with(syntax);
            lines[i] = Arc::new(line)
        }
        end = i
    }
}
impl<L: Language> Document<L> {
    pub fn new(language: L, source: &[u16]) -> Self {
        let mut cache = Cache::default();
        let mut temp = TokenSink::default();
        let rows: Vec<_> = source.split_inclusive(|&c| c == 10).collect();
        let lexer = language.lexer();
        let marked = rows.iter().filter(|row| lexer.marks(row)).count();
        let mut state = opening(lexer, rows.first().copied().unwrap_or_default(), marked);
        let mut lines = Vec::with_capacity(rows.len());
        let mut pack = Pack::new(source);
        for line in rows {
            lines.push(scan(
                language,
                (line, pack.take(line.len())),
                &mut state,
                &mut cache,
                &mut temp,
            ))
        }
        pack.finish_lines();
        settle(&mut lines, None);
        let green = tree::patch(&tree::empty(), 0, 0, &lines);
        Self {
            language,
            root: bulk(&lines),
            marked,
            green,
            cache: Arc::new(Mutex::new(cache)),
            rebuilt: lines.len(),
            suffix: 0,
            changed: 0..source.len(),
        }
    }
    pub fn red(&self) -> Red<'_, L> {
        Red::new(self)
    }
    /// All token errors in source order, followed by any end-of-input error.
    pub fn diagnostics(&self) -> Vec<Diagnostic<L::Token>> {
        self.diagnostics_in(0..self.width()).unwrap()
    }
    /// The errors that overlap a range, and the missing syntax in it or at
    /// either end.
    pub fn diagnostics_in(&self, range: Range<usize>) -> Option<Vec<Diagnostic<L::Token>>> {
        let mut out = Vec::new();
        self.walk(range, L::Token::is_error, &mut |kind, range| {
            out.push(Diagnostic { kind, range })
        })?;
        Some(out)
    }
    /// The tokens that overlap a range, in source order, and the missing syntax
    /// in it or at either end. An end-of-input error comes last. This reads the
    /// lines that touch the range, or the whole blocks they are in, as
    /// [`Self::visit_tree`] does.
    pub fn visit_tokens(
        &self,
        range: Range<usize>,
        f: &mut dyn FnMut(L::Token, Range<usize>),
    ) -> Option<()> {
        if !L::BLOCKS {
            return self.walk(range, |_| true, f);
        }
        self.visit_tree(range.clone(), &mut |kind, at, _| {
            if let Kind::Token(kind) = kind
                && within(&at, &range)
            {
                f(kind, at)
            }
        })?;
        self.finish(&range, f);
        Some(())
    }
    /// Every element that overlaps a range or touches it, with its range and
    /// depth, parents first. The tokens are the whole text, in order. An
    /// end-of-input error isn't among them.
    ///
    /// A language can read a whole block for any part of it, as Markdown does with
    /// a paragraph, and nothing is kept for the next call. So read each visible
    /// range in one call, not line by line. What overlaps or touches a line in it is
    /// what a call for that line alone would give.
    pub fn visit_tree(
        &self,
        range: Range<usize>,
        f: &mut dyn FnMut(ElementKind<L>, Range<usize>, usize),
    ) -> Option<()> {
        if range.start > range.end || range.end > self.width() {
            return None;
        }
        self.green.visit(self.language, &range, f);
        Some(())
    }
    /// Most tokens aren't errors, so a list of errors drops them first.
    fn walk(
        &self,
        range: Range<usize>,
        wanted: impl Fn(L::Token) -> bool,
        f: &mut dyn FnMut(L::Token, Range<usize>),
    ) -> Option<()> {
        if range.start > range.end || range.end > self.width() {
            return None;
        }
        sequence::visit_touching(&self.root, 0, &range, &mut |row: &Arc<Line<L>>, start| {
            let mut pos = start;
            for t in row.tokens.iter() {
                if wanted(t.kind) {
                    let at = pos..pos + t.width;
                    if within(&at, &range) {
                        f(t.kind, at)
                    }
                }
                pos += t.width
            }
        });
        self.finish(&range, f);
        Some(())
    }
    /// The end-of-input error, if a range reaches the end.
    fn finish(&self, range: &Range<usize>, f: &mut dyn FnMut(L::Token, Range<usize>)) {
        let end = self.width();
        if range.end < end {
            return;
        }
        let last = self.line_count().checked_sub(1).and_then(|i| self.line(i));
        let lexer = self.language.lexer();
        let state = last.map_or_else(|| opening(lexer, &[], 0), |(_, row)| row.after.clone());
        if let Some(kind) = lexer.end(&state) {
            assert!(kind.is_error(), "only an error can take no width");
            f(kind, end..end)
        }
    }
    pub fn green(&self) -> &Green<L> {
        &self.green
    }
    pub fn line_count(&self) -> usize {
        len(&self.root)
    }
    pub fn width(&self) -> usize {
        width(&self.root)
    }
    pub fn line(&self, index: usize) -> Option<(usize, &Arc<Line<L>>)> {
        if index >= self.line_count() {
            return None;
        }
        Some(at(self.root.as_ref()?, index))
    }
    pub fn line_index(&self, pos: usize) -> Option<usize> {
        if pos >= self.width() {
            return None;
        }
        Some(locate(self.root.as_ref()?, pos))
    }
    pub fn line_at(&self, pos: usize) -> Option<(usize, usize, &Arc<Line<L>>)> {
        if pos > self.width() {
            return None;
        }
        let i = self
            .line_index(pos)
            .or_else(|| self.line_count().checked_sub(1))?;
        let (start, line) = self.line(i)?;
        Some((i, start, line))
    }
    pub fn replace(&self, target: &Red<'_, L>, insert: &[u16]) -> Option<Self> {
        if !std::ptr::eq(self, target.doc) {
            return None;
        }
        self.edit(target.range(), insert)
    }
    pub fn edit(&self, range: std::ops::Range<usize>, insert: &[u16]) -> Option<Self> {
        if range.start > range.end || range.end > self.width() {
            return None;
        }
        let count = self.line_count();
        let mut first = self.line_index(range.start).unwrap_or(count);
        if first == count && count > 0 && self.line(count - 1)?.1.source.last() != Some(&10) {
            first -= 1
        }
        let mut middle = Vec::new();
        let mut start = if let Some((start, row)) = self.line(first) {
            middle.extend_from_slice(&row.source[..range.start - start]);
            start
        } else {
            self.width()
        };
        middle.extend_from_slice(insert);
        let mut end = self.line_index(range.end).unwrap_or(count);
        if let Some((at, row)) = self.line(end)
            && (range.end != at || (!middle.is_empty() && middle.last() != Some(&10)))
        {
            middle.extend_from_slice(&row.source[range.end - at..]);
            end += 1
        }
        let lexer = self.language.lexer();
        let old = |i| &*self.line(i).unwrap().1.source;
        let rows: Vec<_> = middle.split_inclusive(|&c| c == 10).collect();
        // Without marked lines, as in most languages, this looks at none.
        let cut = (first..end)
            .filter(|&i| lexer.marks(old(i)))
            .take(self.marked)
            .count();
        let added = rows.iter().filter(|row| lexer.marks(row)).count();
        let marked = self.marked - cut + added;
        let top = if first > 0 {
            old(0)
        } else if let Some(row) = rows.first() {
            row
        } else if end < count {
            old(end)
        } else {
            &[]
        };
        let mut state = opening(lexer, top, marked);
        let mut changed = vec![];
        let mut temp = TokenSink::default();
        let mut cache = self.cache.lock().unwrap();
        if first > 0 && state == self.line(0)?.1.before {
            state = self.line(first - 1)?.1.after.clone()
        } else {
            for i in 0..first {
                let source = &self.line(i)?.1.source;
                changed.push(scan(
                    self.language,
                    (source, source.clone()),
                    &mut state,
                    &mut cache,
                    &mut temp,
                ))
            }
            (first, start) = (0, 0)
        }
        let mut pack = Pack::new(&middle);
        for line in rows {
            changed.push(scan(
                self.language,
                (line, pack.take(line.len())),
                &mut state,
                &mut cache,
                &mut temp,
            ))
        }
        pack.finish_lines();
        while let Some((_, row)) = self.line(end) {
            if state == row.before {
                break;
            }
            changed.push(scan(
                self.language,
                (&row.source, row.source.clone()),
                &mut state,
                &mut cache,
                &mut temp,
            ));
            end += 1
        }
        drop(cache);
        let (rebuilt, suffix) = (changed.len(), count - end);
        // What the edit did to a block can show at both ends of it.
        let mut reach = 0;
        if L::BLOCKS {
            let joins = |i| self.line(i).is_some_and(|(_, row)| row.joins());
            let mut last = end;
            while joins(last) {
                reach += self.line(last)?.1.source.len();
                last += 1
            }
            let more = (last > end).then(|| &**self.line(last - 1).unwrap().1);
            let mut head = first;
            if changed.first().map_or(last > end, |row| row.joins()) || joins(first) {
                while head > 0 {
                    head -= 1;
                    if !joins(head) {
                        break;
                    }
                }
            }
            if head < first {
                let row = self.line(head)?.1;
                let tail = changed.iter().take_while(|row| row.joins()).count();
                let end = if tail == changed.len() && more.is_some() {
                    more
                } else if tail > 0 {
                    Some(&*changed[tail - 1])
                } else {
                    (first - 1 > head).then(|| &**self.line(first - 1).unwrap().1)
                };
                let syntax = row.settled(end);
                start = self.line(head)?.0;
                if syntax != row.syntax {
                    let row = Arc::new(row.with(syntax));
                    let kept = (head + 1..first).map(|i| self.line(i).unwrap().1.clone());
                    changed = std::iter::once(row).chain(kept).chain(changed).collect();
                    first = head
                }
            }
            settle(&mut changed, more)
        }
        let past = self.line(end).map_or(self.width(), |(pos, _)| pos);
        let from = self.line(first).map_or(self.width(), |(pos, _)| pos);
        let green = tree::patch(&self.green, from, past, &changed);
        let root = if end == first + 1 && changed.len() == 1 {
            Some(replace(self.root.as_ref()?, first, changed[0].clone()))
        } else {
            let (prefix, tail) = split(self.root.clone(), first);
            let (_, suffix) = split(tail, end - first);
            join(join(prefix, bulk(&changed)), suffix)
        };
        assert_eq!(green.width(), width(&root));
        let size = self.width() - range.len() + insert.len();
        assert_eq!(width(&root), size);
        Some(Self {
            language: self.language,
            root,
            marked,
            green,
            cache: self.cache.clone(),
            rebuilt,
            suffix,
            changed: start..size - (self.width() - past) + reach,
        })
    }
}
pub mod nested;

impl<L: Language> Document<L> {
    /// Borrow a source range without materializing the document.
    pub fn visit_text(
        &self,
        range: std::ops::Range<usize>,
        f: &mut dyn FnMut(&[u16]),
    ) -> Option<()> {
        if range.start > range.end || range.end > self.width() {
            return None;
        }
        sequence::visit_lines(&self.root, range, f);
        Some(())
    }
}
