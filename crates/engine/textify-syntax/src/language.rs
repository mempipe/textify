//! All state needed to restart at a physical line must be present in the
//! checkpoints. Lexers and parsers operate in UTF-16 units including line ends.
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
pub struct TokenSink<K>(pub(crate) Vec<Token<K>>, usize);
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
    type State: Copy + Default + Eq;
    fn lex(self, line: &[u16], state: &mut Self::State, out: &mut TokenSink<Self::Kind>);
    /// An error at the end of the input, if the final state requires one.
    /// The returned kind must satisfy [`TokenKind::is_error`].
    fn end(self, _state: Self::State) -> Option<Self::Kind> {
        None
    }
}

pub trait Parser: Copy {
    type Token: TokenKind;
    type Kind: Copy + Debug + Eq;
    type State: Copy + Default + Eq;
    fn parse(
        self,
        line: &[u16],
        tokens: &[Token<Self::Token>],
        state: &mut Self::State,
    ) -> Syntax<Self::Kind>;
    /// Return a nesting level to open an indentation branch. None attaches
    /// this physical line to the current group. The default produces flat rows.
    /// A language that needs more than this implements [`Language::place`].
    fn branch(self, _: &Syntax<Self::Kind>) -> Option<usize> {
        None
    }
}

pub type LexState<L> = <<L as Language>::Lexer as Lexer>::State;
pub type ParseState<L> = <<L as Language>::Parser as Parser>::State;
pub type Checkpoint<L> = (LexState<L>, ParseState<L>);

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

pub trait Language: Copy {
    type Token: TokenKind;
    type Syntax: Copy + Debug + Eq;
    type Lexer: Lexer<Kind = Self::Token>;
    type Parser: Parser<Token = Self::Token, Kind = Self::Syntax>;
    fn lexer(self) -> Self::Lexer;
    fn parser(self) -> Self::Parser;
    /// Where a line goes, given the lexer's state before it. The default opens
    /// the branches that [`Parser::branch`] does.
    fn place(self, s: &Syntax<Self::Syntax>, _before: LexState<Self>) -> Place {
        self.parser().branch(s).map_or(Place::Stays, Place::Opens)
    }
}
