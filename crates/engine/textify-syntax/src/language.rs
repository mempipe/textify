//! All state needed to restart at a physical line must be present in the
//! lexer's state. Lexers and parsers operate in UTF-16 units including line ends.
use crate::{ElementKind, Line};
use std::{fmt::Debug, ops::Range};

pub trait TokenKind: Copy + Debug + Eq + 'static {
    /// Dense IDs below 32768. The table must be the inverse of id().
    const ALL: &'static [Self];
    fn id(self) -> u16;
    /// Recognize grammar literals that can use the one-word representation.
    fn is_literal(self, _text: &[u16]) -> bool {
        false
    }
    /// Kinds that report an error. In a line language, only these can take no
    /// width. In a nested one, they are the kinds `Builder::issue` makes.
    fn is_error(self) -> bool {
        false
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic<K> {
    pub kind: K,
    pub range: Range<usize>,
}

/// Whether a token or an error at `item` belongs to a query for `range`. Text
/// has to overlap it. Missing syntax has no text, so it also belongs when it is
/// at either end.
pub(crate) fn within(item: &Range<usize>, range: &Range<usize>) -> bool {
    if item.is_empty() {
        range.start <= item.start && item.start <= range.end
    } else {
        item.start < range.end && range.start < item.end
    }
}

/// More zero-width tokens than this in a row means the grammar has stopped
/// advancing. JSON at its deepest nesting needs about 130.
const MAX_STALLED: usize = 1024;
pub(crate) fn stalled(count: &mut usize) {
    *count += 1;
    assert!(
        *count <= MAX_STALLED,
        "a grammar emitted more than {MAX_STALLED} zero-width tokens in a row"
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token<K> {
    pub kind: K,
    pub width: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Syntax<N> {
    pub kind: N,
    pub level: usize,
}

/// Reused for every scanned line. Zero-length optional pieces are omitted.
pub struct TokenSink<K>(Vec<Token<K>>, usize);
impl<K> Default for TokenSink<K> {
    fn default() -> Self {
        Self(Vec::with_capacity(8), 0)
    }
}
impl<K> TokenSink<K> {
    #[inline]
    pub fn emit(&mut self, kind: K, width: usize) {
        if width > 0 {
            self.0.push(Token { kind, width });
            self.1 = 0
        }
    }
    /// Syntax the line should have here but doesn't. The kind must be an error.
    pub fn missing(&mut self, kind: K) {
        stalled(&mut self.1);
        self.0.push(Token { kind, width: 0 })
    }
    pub fn clear(&mut self) {
        self.0.clear();
        self.1 = 0
    }
    pub fn tokens(&self) -> &[Token<K>] {
        &self.0
    }
}

pub trait Lexer: Copy {
    type Kind: TokenKind;
    type State: Clone + Default + Eq;
    /// Whether a line below the first one can change the state before the first
    /// one. Only the text of the line decides this. A document counts these lines.
    fn marks(self, _line: &[u16]) -> bool {
        false
    }
    /// The state before the first line. `marked` is whether any line below it
    /// [marks](Self::marks). An empty document has an empty first line.
    fn start(self, _first: &[u16], _marked: bool) -> Self::State {
        Default::default()
    }
    fn lex(self, line: &[u16], state: &mut Self::State, out: &mut TokenSink<Self::Kind>);
    /// An error at the end of the input, if the final state requires one.
    /// The returned kind must satisfy [`TokenKind::is_error`].
    fn end(self, _state: &Self::State) -> Option<Self::Kind> {
        None
    }
}

pub type LexState<L> = <<L as Language>::Lexer as Lexer>::State;

/// Where a line goes among the branches that are open before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// In the innermost branch.
    Stays,
    /// First in a new branch at this level. Those at this level and deeper end.
    Opens(usize),
    /// After the branches at this level and deeper, which end. The next line
    /// can't stay, and its level can't be higher.
    Ends(usize),
}

/// One of the branches that a line opens, from the outermost in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group<N> {
    pub level: usize,
    /// Its name in the tree. Without one it is a plain branch.
    pub kind: Option<N>,
    /// How much of the line comes before it.
    pub start: usize,
}

pub trait Language: Copy {
    /// Whether lines can join the block of the line before them, or have more in
    /// them than their tokens say. Without this, nothing looks for either.
    const BLOCKS: bool = false;
    type Token: TokenKind;
    type Syntax: Copy + Debug + Eq;
    type Lexer: Lexer<Kind = Self::Token>;
    fn lexer(self) -> Self::Lexer;
    /// What a line is depends only on its own text and tokens. What depends on
    /// the lines before it belongs in the lexer's state.
    fn parse(self, line: &[u16], tokens: &[Token<Self::Token>]) -> Syntax<Self::Syntax>;
    /// Where a line goes, given the lexer's state before and after it. By default every
    /// line stays, which gives flat rows.
    fn place(
        self,
        _syntax: &Syntax<Self::Syntax>,
        _before: &LexState<Self>,
        _after: &LexState<Self>,
    ) -> Place {
        Place::Stays
    }
    /// The branches this line opens, from the outermost in. The first is at the
    /// level that [`Place::Opens`] gives, and each next one is at a higher level.
    fn group(self, line: &Line<Self>, index: usize) -> Option<Group<Self::Syntax>> {
        match line.place() {
            Place::Opens(level) if index == 0 => Some(Group {
                level,
                kind: None,
                start: 0,
            }),
            _ => None,
        }
    }
    /// Whether a line belongs to the block of the line before it. Such a line
    /// must stay in its place. Only asked with [`Self::BLOCKS`].
    fn joins(self, _syntax: &Syntax<Self::Syntax>) -> bool {
        false
    }
    /// What the first line of a block is, once its last line is known. That can
    /// change the line's place. `first` may be the result of an earlier call.
    fn settle(
        self,
        first: Syntax<Self::Syntax>,
        _last: Option<&Syntax<Self::Syntax>>,
    ) -> Syntax<Self::Syntax> {
        first
    }
    /// How much of a line comes before its own text, such as the mark of a quote
    /// that it is in.
    fn margin(self, _line: &Line<Self>) -> usize {
        0
    }
    /// A block that its lines alone don't describe, such as a paragraph with a
    /// link. `rows` has all its lines with their positions, and `skip` is how
    /// much of the first comes before it. A block is one line, or the lines of a
    /// named branch. Gives the block's elements, itself included, parents first,
    /// each with its depth. They must hold all of its text. What doesn't touch
    /// `range` can be left out. False if the tokens say it all.
    fn inside(
        self,
        _rows: &[(usize, &Line<Self>)],
        _skip: usize,
        _range: &Range<usize>,
        _f: &mut dyn FnMut(ElementKind<Self>, Range<usize>, usize),
    ) -> bool {
        false
    }
}
