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
//! - Errors come from the lexer. When only the parser's state changes, a line
//!   keeps its tokens, and its errors with them.
//! - Each line is read alone from its checkpoint, so an error can depend only
//!   on the line and the state the checkpoint holds.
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
pub use tree::Kind;
pub struct Line<L: Language> {
    pub source: Text,
    pub tokens: Arc<Layout<L::Token>>,
    pub syntax: Syntax<L::Syntax>,
    parser: L::Parser,
    before: Checkpoint<L>,
    after: Checkpoint<L>,
}
impl<L: Language> Line<L> {
    fn level(&self) -> Option<usize> {
        self.parser.branch(&self.syntax)
    }
    pub fn before(&self) -> Checkpoint<L> {
        self.before
    }
    pub fn after(&self) -> Checkpoint<L> {
        self.after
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
    green: Green<L>,
    cache: Arc<Mutex<Cache<L::Token>>>,
    pub rebuilt: usize,
    pub lexed: usize,
    pub suffix: usize,
    /// The lines the last edit parsed again, as a range of this text. Every
    /// token outside it is as before.
    pub changed: std::ops::Range<usize>,
}
fn scan<L: Language>(
    lang: L,
    (line, source): (&[u16], Text),
    state: &mut Checkpoint<L>,
    cache: &mut Cache<L::Token>,
    temp: &mut TokenSink<L::Token>,
    cached: Option<&Line<L>>,
) -> Arc<Line<L>> {
    temp.clear();
    let before = *state;
    let (syntax, tokens) = if let Some(row) = cached {
        state.0 = row.after.0;
        temp.0.extend(row.tokens.iter());
        (
            lang.parser().parse(line, temp.tokens(), &mut state.1),
            row.tokens.clone(),
        )
    } else {
        lang.lexer().lex(line, &mut state.0, temp);
        let syntax = lang.parser().parse(line, temp.tokens(), &mut state.1);
        (syntax, cache.pack(line, temp.tokens()))
    };
    Arc::new(Line {
        source,
        tokens,
        syntax,
        parser: lang.parser(),
        before,
        after: *state,
    })
}
impl<L: Language> Document<L> {
    pub fn new(language: L, source: &[u16]) -> Self {
        let mut cache = Cache::default();
        let mut temp = TokenSink::default();
        let mut state = Default::default();
        let mut lines = Vec::with_capacity(source.len() / 16);
        let mut pack = Pack::new(source);
        for line in source.split_inclusive(|&c| c == 10) {
            lines.push(scan(
                language,
                (line, pack.take(line.len())),
                &mut state,
                &mut cache,
                &mut temp,
                None,
            ))
        }
        pack.finish_lines();
        let green = tree::patch(&tree::empty(), 0, 0, &lines);
        Self {
            language,
            root: bulk(&lines),
            green,
            cache: Arc::new(Mutex::new(cache)),
            rebuilt: lines.len(),
            lexed: lines.len(),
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
    /// in it or at either end. An end-of-input error comes last. Only the lines
    /// that touch the range are read.
    pub fn visit_tokens(
        &self,
        range: Range<usize>,
        f: &mut dyn FnMut(L::Token, Range<usize>),
    ) -> Option<()> {
        self.walk(range, |_| true, f)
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
        let end = self.width();
        if range.end == end {
            let last = self.line_count().checked_sub(1).and_then(|i| self.line(i));
            let state = last.map_or_else(Default::default, |(_, row)| row.after.0);
            if let Some(kind) = self.language.lexer().end(state) {
                assert!(kind.is_error(), "only an error can take no width");
                f(kind, end..end)
            }
        }
        Some(())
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
    fn matches(&self, mut pos: usize, mut text: &[u16]) -> bool {
        while !text.is_empty() {
            let Some((_, start, row)) = self.line_at(pos) else {
                return false;
            };
            let rest = &row.source[pos - start..];
            let n = rest.len().min(text.len());
            if n == 0 || rest[..n] != text[..n] {
                return false;
            }
            pos += n;
            text = &text[n..]
        }
        true
    }
    pub fn edit(&self, range: std::ops::Range<usize>, insert: &[u16]) -> Option<Self> {
        if range.start > range.end || range.end > self.width() {
            return None;
        }
        let count = self.line_count();
        if range.len() == insert.len() && self.matches(range.start, insert) {
            // Whole lines, as for other edits, so no token is cut.
            let line = |pos| {
                self.line_at(pos)
                    .map_or(0..0, |(_, start, row)| start..start + row.source.len())
            };
            let last = range.end.saturating_sub(1).max(range.start);
            return Some(Self {
                language: self.language,
                root: self.root.clone(),
                green: self.green.clone(),
                cache: self.cache.clone(),
                rebuilt: 0,
                lexed: 0,
                suffix: count,
                changed: line(range.start).start..line(last).end,
            });
        }
        let mut first = self.line_index(range.start).unwrap_or(count);
        if first == count && count > 0 && self.line(count - 1)?.1.source.last() != Some(&10) {
            first -= 1
        }
        let mut state = if first == 0 {
            Default::default()
        } else {
            self.line(first - 1)?.1.after
        };
        let mut middle = Vec::new();
        let start = if let Some((start, row)) = self.line(first) {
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
        let mut changed = vec![];
        let mut temp = TokenSink::default();
        let mut cache = self.cache.lock().unwrap();
        let mut pack = Pack::new(&middle);
        for line in middle.split_inclusive(|&c| c == 10) {
            changed.push(scan(
                self.language,
                (line, pack.take(line.len())),
                &mut state,
                &mut cache,
                &mut temp,
                None,
            ))
        }
        pack.finish_lines();
        let mut lexed = changed.len();
        while let Some((_, row)) = self.line(end) {
            if state == row.before {
                break;
            }
            let cached = if state.0 == row.before.0 {
                Some(&**row)
            } else {
                lexed += 1;
                None
            };
            changed.push(scan(
                self.language,
                (&row.source, row.source.clone()),
                &mut state,
                &mut cache,
                &mut temp,
                cached,
            ));
            end += 1
        }
        drop(cache);
        let past = self.line(end).map_or(self.width(), |(pos, _)| pos);
        let green = tree::patch(&self.green, start, past, &changed);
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
            green,
            cache: self.cache.clone(),
            rebuilt: changed.len(),
            lexed,
            suffix: count - end,
            changed: start..size - (self.width() - past),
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
