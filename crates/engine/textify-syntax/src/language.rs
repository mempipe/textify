//! All state needed to restart at a physical line must be present in the
//! checkpoints. Lexers and parsers operate in UTF-16 units including line ends.
use std::fmt::Debug;

pub trait TokenKind: Copy + Debug + Eq + 'static {
    /// Dense IDs below 32768. The table must be the inverse of id().
    const ALL: &'static [Self];
    fn id(self) -> u16;
    /// Recognize grammar literals that can use the one-word representation.
    fn is_literal(self, _text: &[u16]) -> bool {
        false
    }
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
pub struct TokenSink<K>(pub(crate) Vec<Token<K>>);
impl<K> Default for TokenSink<K> {
    fn default() -> Self {
        Self(Vec::with_capacity(8))
    }
}
impl<K> TokenSink<K> {
    #[inline]
    pub fn emit(&mut self, kind: K, width: usize) {
        if width > 0 {
            self.0.push(Token { kind, width })
        }
    }
    pub fn clear(&mut self) {
        self.0.clear()
    }
    pub fn tokens(&self) -> &[Token<K>] {
        &self.0
    }
}

pub trait Lexer: Copy {
    type Kind: TokenKind;
    type State: Copy + Default + Eq;
    fn lex(self, line: &[u16], state: &mut Self::State, out: &mut TokenSink<Self::Kind>);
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
    fn branch(self, _: &Syntax<Self::Kind>) -> Option<usize> {
        None
    }
}

pub type LexState<L> = <<L as Language>::Lexer as Lexer>::State;
pub type ParseState<L> = <<L as Language>::Parser as Parser>::State;
pub type Checkpoint<L> = (LexState<L>, ParseState<L>);

pub trait Language: Copy {
    type Token: TokenKind;
    type Syntax: Copy + Debug + Eq;
    type Lexer: Lexer<Kind = Self::Token>;
    type Parser: Parser<Token = Self::Token, Kind = Self::Syntax>;
    fn lexer(self) -> Self::Lexer;
    fn parser(self) -> Self::Parser;
    /// Optional fused scan. Only valid when both checkpoints remain unchanged.
    /// A miss falls back to the ordinary lexer and parser with an empty sink.
    fn direct(
        self,
        _: &[u16],
        _: LexState<Self>,
        _: ParseState<Self>,
        _: &mut TokenSink<Self::Token>,
    ) -> Option<Syntax<Self::Syntax>> {
        None
    }
}
