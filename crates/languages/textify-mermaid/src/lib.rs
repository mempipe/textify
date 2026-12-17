//! Incremental Mermaid mindmap subset. Indentation counts UTF-16 units.
use textify_syntax::{Language, Lexer, Parser, Syntax, Token, TokenKind, TokenSink};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum MermaidToken {
    Label,
    Id,
    Open,
    Close,
    Indent,
    Unknown,
    Comment,
    Literal,
    Fence,
    Eol,
}
use MermaidToken::*;
impl TokenKind for MermaidToken {
    const ALL: &'static [Self] = &[
        Label, Id, Open, Close, Indent, Unknown, Comment, Literal, Fence, Eol,
    ];
    fn id(self) -> u16 {
        self as u16
    }
    fn is_literal(self, s: &[u16]) -> bool {
        match self {
            Indent => matches!(s, [9] | [9, 9]) || (s.len() <= 16 && s.iter().all(|&v| v == 32)),
            Open | Close | Fence | Eol => true,
            _ => false,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MermaidSyntax {
    Item,
    Error,
    Trivia,
    Header,
}
#[derive(Clone, Copy)]
pub struct Mermaid;
#[derive(Clone, Copy)]
pub struct MermaidLexer;
#[derive(Clone, Copy)]
pub struct MermaidParser;
type Sink = TokenSink<MermaidToken>;

fn eq(s: &[u16], ascii: &[u8]) -> bool {
    s.iter().copied().eq(ascii.iter().map(|&x| u16::from(x)))
}
fn body(line: &[u16]) -> &[u16] {
    if let Some(s) = line.strip_suffix(&[10]) {
        s.strip_suffix(&[13]).unwrap_or(s)
    } else {
        line
    }
}

fn identifier(s: &[u16]) -> bool {
    let alpha = |c: u16| matches!(c,65..=90|97..=122|95);
    s.is_empty()
        || (alpha(s[0])
            && s[1..]
                .iter()
                .all(|&c| alpha(c) || matches!(c, 45 | 48..=57)))
}
fn shape(text: &[u16], p: usize, emit: &mut impl FnMut(MermaidToken, usize)) -> bool {
    let (open, close) = if text[p] == 91 {
        (&[91][..], &[93][..])
    } else {
        (&[40, 40][..], &[41, 41][..])
    };
    let label = text[p..]
        .strip_prefix(open)
        .and_then(|x| x.strip_suffix(close))
        .filter(|x| !x.contains(&open[0]) && !x.contains(&close[0]) && identifier(&text[..p]));
    if let Some(s) = label {
        emit(Id, p);
        emit(Open, open.len());
        emit(Label, s.len());
        emit(Close, close.len());
        true
    } else {
        false
    }
}
impl Language for Mermaid {
    type Token = MermaidToken;
    type Syntax = MermaidSyntax;
    type Lexer = MermaidLexer;
    type Parser = MermaidParser;
    fn lexer(self) -> MermaidLexer {
        MermaidLexer
    }
    fn parser(self) -> MermaidParser {
        MermaidParser
    }
    fn direct(
        self,
        src: &[u16],
        literal: bool,
        ready: bool,
        out: &mut Sink,
    ) -> Option<Syntax<MermaidSyntax>> {
        if literal || !ready {
            return None;
        }
        let line = body(src);
        let i = line.iter().take_while(|&&c| c == 32).count();
        let b = &line[i..];
        if b.is_empty() || i > 16 || b[0] == 9 || b.starts_with(&[37, 37]) || b == [126, 126, 126] {
            return None;
        }
        out.emit(Indent, i);
        if let Some(p) = b.iter().position(|&x| matches!(x, 40 | 41 | 91 | 93)) {
            if !shape(b, p, &mut |k, w| out.emit(k, w)) {
                out.clear();
                return None;
            }
        } else {
            out.emit(Label, b.len());
        }
        out.emit(Eol, src.len() - line.len());
        Some(Syntax {
            kind: MermaidSyntax::Item,
            level: i,
        })
    }
}
impl Lexer for MermaidLexer {
    type State = bool;
    type Kind = MermaidToken;
    fn lex(self, src: &[u16], literal: &mut bool, tokens: &mut Sink) {
        self.scan(src, literal, |k, w| tokens.emit(k, w))
    }
}
impl MermaidLexer {
    /// Map guest tokens directly into a host sink. Optional pieces may have width zero.
    pub fn scan(self, src: &[u16], literal: &mut bool, mut emit: impl FnMut(MermaidToken, usize)) {
        let line = body(src);
        let i = line.iter().take_while(|&&c| c == 32 || c == 9).count();
        emit(Indent, i);
        let text = &line[i..];
        if text == [126, 126, 126] {
            *literal = !*literal;
            emit(Fence, 3)
        } else if *literal {
            emit(Literal, text.len())
        } else if text.starts_with(&[37, 37]) {
            emit(Comment, text.len())
        } else if let Some(p) = text.iter().position(|&c| matches!(c, 91 | 93 | 40 | 41)) {
            if !shape(text, p, &mut emit) {
                emit(Unknown, text.len())
            }
        } else {
            emit(Label, text.len())
        }
        emit(Eol, src.len() - line.len());
    }
}
impl Parser for MermaidParser {
    type State = bool;
    type Token = MermaidToken;
    type Kind = MermaidSyntax;
    fn branch(self, s: &Syntax<MermaidSyntax>) -> Option<usize> {
        (s.kind == MermaidSyntax::Item).then_some(s.level)
    }
    fn parse(
        self,
        line: &[u16],
        tokens: &[Token<MermaidToken>],
        ready: &mut bool,
    ) -> Syntax<MermaidSyntax> {
        self.classify(line, tokens.iter().copied(), ready)
    }
}
impl MermaidParser {
    /// Allows host languages to reuse the guest parser over mapped token kinds.
    pub fn classify(
        self,
        line: &[u16],
        tokens: impl Iterator<Item = Token<MermaidToken>>,
        ready: &mut bool,
    ) -> Syntax<MermaidSyntax> {
        let mut tokens = tokens.peekable();
        let indent = tokens
            .peek()
            .filter(|t| t.kind == Indent)
            .map_or(0, |t| t.width);
        let kind = match tokens
            .find(|t| t.kind != Indent && t.kind != Eol)
            .map(|t| t.kind)
        {
            None | Some(Comment | Literal | Fence) => MermaidSyntax::Trivia,
            _ if !*ready && eq(&body(line)[indent..], b"mindmap") => {
                *ready = true;
                MermaidSyntax::Header
            }
            Some(Unknown) => MermaidSyntax::Error,
            _ if !*ready => MermaidSyntax::Error,
            _ => MermaidSyntax::Item,
        };
        Syntax {
            kind,
            level: indent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use textify_syntax::Document;
    #[test]
    fn direct_matches_lexer_and_parser() {
        for (i, k) in MermaidToken::ALL.iter().enumerate() {
            assert_eq!(i, k.id() as usize)
        }
        let mut out = TokenSink::default();
        for indent in ["", "  ", "\t", "                 "] {
            for label in ["A", "%% note", "a[🧪]", "id((x))", "[]", "a(", "~~~", ""] {
                for term in ["", "\n", "\r\n"] {
                    let s: Vec<u16> = format!("{indent}{label}{term}").encode_utf16().collect();
                    if s.is_empty() {
                        continue;
                    }
                    let mut src: Vec<u16> = "mindmap\n".encode_utf16().collect();
                    src.extend(&s);
                    let d = Document::new(Mermaid, &src);
                    let row = d.line(1).unwrap().1;
                    let (mut mode, mut ready) = (false, true);
                    out.clear();
                    MermaidLexer.lex(&s, &mut mode, &mut out);
                    assert_eq!(row.tokens.iter().collect::<Vec<_>>(), out.tokens());
                    assert_eq!(
                        row.syntax,
                        MermaidParser.parse(&s, out.tokens(), &mut ready)
                    );
                    assert_eq!(row.after(), (mode, ready));
                }
            }
        }
    }
}
