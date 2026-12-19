//! All state needed to restart at a physical line must be present in the
//! checkpoints. Lexers and parsers operate in UTF-16 units including line ends.
//!
//! # Errors
//!
//! A line language reports errors as tokens whose kind is an error, by
//! [`TokenKind::is_error`]. `Document::diagnostics` lists them. A language
//! with no error kinds reports nothing and needs no changes.
//!
//! - Missing syntax is a token with no width, from [`TokenSink::missing`].
//! - Unexpected text is a token that keeps its width, from [`TokenSink::emit`].
//! - The line keeps its own kind, so a line with a missing part is still
//!   recognized.
//! - Errors come from the lexer. When only the parser's state changes, a line
//!   keeps its tokens, and its errors with them.
//! - Every token advances, except missing ones. More than 1024 missing tokens
//!   in a row stop the parse with a panic.
//! - A line is recovered alone, from its checkpoint. An error must depend on
//!   nothing the checkpoint doesn't hold.
//! - A language that embeds another passes the guest's missing tokens on with
//!   `missing`, because `emit` drops a token with no width. Its kinds for the
//!   guest's errors must be errors too.
//! - A missing token takes one word when `is_literal` accepts its kind, and
//!   two otherwise.
use std::{fmt::Debug, ops::Range};

pub trait TokenKind: Copy + Debug + Eq + 'static {
    /// Dense IDs below 32768. The table must be the inverse of id().
    const ALL: &'static [Self];
    fn id(self) -> u16;
    /// Recognize grammar literals that can use the one-word representation.
    fn is_literal(self, _text: &[u16]) -> bool {
        false
    }
    /// Kinds that report an error. Only these can take no width, as missing
    /// syntax. One with a width is unexpected text, kept as written.
    fn is_error(self) -> bool {
        false
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic<K> {
    pub kind: K,
    pub range: Range<usize>,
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
