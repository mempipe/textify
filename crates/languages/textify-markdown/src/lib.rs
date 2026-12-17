//! ATX headings and triple-backtick fences at column zero, with optional guest parsing.
#[cfg(feature = "mermaid")]
use textify_mermaid::{MermaidLexer, MermaidParser, MermaidSyntax, MermaidToken as M};
use textify_syntax::{Language, Lexer, Parser, Syntax, Token, TokenKind, TokenSink};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkdownToken {
    Text,
    Hashes,
    Eol,
    CodeFence,
    EndFence,
    Code,
    #[cfg(feature = "mermaid")]
    MermaidFence,
    #[cfg(feature = "mermaid")]
    Guest(M),
}
use MarkdownToken::*;
impl TokenKind for MarkdownToken {
    const ALL: &'static [Self] = {
        #[cfg(feature = "mermaid")]
        {
            &[
                Text,
                Hashes,
                Eol,
                CodeFence,
                EndFence,
                Code,
                MermaidFence,
                Guest(M::Label),
                Guest(M::Id),
                Guest(M::Open),
                Guest(M::Close),
                Guest(M::Indent),
                Guest(M::Unknown),
                Guest(M::Comment),
                Guest(M::Literal),
                Guest(M::Fence),
                Guest(M::Eol),
            ]
        }
        #[cfg(not(feature = "mermaid"))]
        {
            &[Text, Hashes, Eol, CodeFence, EndFence, Code]
        }
    };
    fn id(self) -> u16 {
        match self {
            Text => 0,
            Hashes => 1,
            Eol => 2,
            CodeFence => 3,
            EndFence => 4,
            Code => 5,
            #[cfg(feature = "mermaid")]
            MermaidFence => 6,
            #[cfg(feature = "mermaid")]
            Guest(k) => 7 + k.id(),
        }
    }
    fn is_literal(self, _s: &[u16]) -> bool {
        match self {
            Eol | Hashes | EndFence => true,
            #[cfg(feature = "mermaid")]
            MermaidFence => true,
            #[cfg(feature = "mermaid")]
            Guest(k) => k.is_literal(_s),
            _ => false,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkdownSyntax {
    Heading,
    Paragraph,
    Code,
    Fence,
    Trivia,
    #[cfg(feature = "mermaid")]
    Guest(MermaidSyntax),
}
#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub enum Mode {
    #[default]
    Prose,
    Code,
    #[cfg(feature = "mermaid")]
    Mermaid(bool),
}
#[derive(Clone, Copy)]
pub struct Markdown;
#[derive(Clone, Copy)]
pub struct MarkdownLexer;
#[derive(Clone, Copy)]
pub struct MarkdownParser;
impl Language for Markdown {
    type Token = MarkdownToken;
    type Syntax = MarkdownSyntax;
    type Lexer = MarkdownLexer;
    type Parser = MarkdownParser;
    fn lexer(self) -> MarkdownLexer {
        MarkdownLexer
    }
    fn parser(self) -> MarkdownParser {
        MarkdownParser
    }
}
impl Lexer for MarkdownLexer {
    type Kind = MarkdownToken;
    type State = Mode;
    fn lex(self, src: &[u16], mode: &mut Mode, out: &mut TokenSink<MarkdownToken>) {
        let s = src
            .strip_suffix(&[13, 10])
            .or_else(|| src.strip_suffix(&[10]))
            .unwrap_or(src);
        if *mode != Mode::Prose && s == [96; 3] {
            *mode = Mode::Prose;
            out.emit(EndFence, s.len());
        } else {
            match mode {
                #[cfg(feature = "mermaid")]
                Mode::Mermaid(literal) => {
                    MermaidLexer.scan(src, literal, |k, w| out.emit(Guest(k), w));
                    return;
                }
                Mode::Code => out.emit(Code, s.len()),
                Mode::Prose if s.starts_with(&[96; 3]) => {
                    *mode = Mode::Code;
                    #[cfg(feature = "mermaid")]
                    if s.iter()
                        .copied()
                        .eq(b"```mermaid".iter().map(|&c| u16::from(c)))
                    {
                        *mode = Mode::Mermaid(false);
                        out.emit(MermaidFence, s.len());
                    } else {
                        out.emit(CodeFence, s.len())
                    }
                    #[cfg(not(feature = "mermaid"))]
                    out.emit(CodeFence, s.len());
                }
                Mode::Prose => {
                    let n = s.iter().take_while(|&&c| c == 35).count();
                    let n = if (1..=6).contains(&n) && (s.len() == n || s[n] == 32) {
                        n
                    } else {
                        0
                    };
                    out.emit(Hashes, n);
                    out.emit(Text, s.len() - n)
                }
            }
        }
        out.emit(Eol, src.len() - s.len())
    }
}
impl Parser for MarkdownParser {
    type Token = MarkdownToken;
    type Kind = MarkdownSyntax;
    type State = bool; // guest header consumed
    fn parse(
        self,
        _line: &[u16],
        t: &[Token<MarkdownToken>],
        state: &mut bool,
    ) -> Syntax<MarkdownSyntax> {
        use MarkdownSyntax as N;
        let kind = match t[0].kind {
            CodeFence | EndFence => {
                *state = false;
                N::Fence
            }
            #[cfg(feature = "mermaid")]
            MermaidFence => {
                *state = false;
                N::Fence
            }
            #[cfg(feature = "mermaid")]
            Guest(_) => {
                let mapped = t.iter().map(|t| {
                    let Guest(kind) = t.kind else {
                        unreachable!("guest line mixed with host tokens")
                    };
                    Token {
                        kind,
                        width: t.width,
                    }
                });
                let guest = MermaidParser.classify(_line, mapped, state);
                return Syntax {
                    kind: N::Guest(guest.kind),
                    level: guest.level,
                };
            }
            Hashes => {
                return Syntax {
                    kind: N::Heading,
                    level: t[0].width,
                };
            }
            Code => N::Code,
            Eol => N::Trivia,
            Text => N::Paragraph,
        };
        Syntax { kind, level: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use textify_syntax::Document;
    #[test]
    fn fences_and_feature_selection() {
        let src: Vec<_> = "# Overview\r\n```mermaid\nmindmap\n  a[Text]\n```\nAfter"
            .encode_utf16()
            .collect();
        let d = Document::new(Markdown, &src);
        assert_eq!(d.line(0).unwrap().1.syntax.kind, MarkdownSyntax::Heading);
        #[cfg(feature = "mermaid")]
        assert_eq!(
            d.line(3).unwrap().1.syntax.kind,
            MarkdownSyntax::Guest(MermaidSyntax::Item)
        );
        #[cfg(not(feature = "mermaid"))]
        assert_eq!(d.line(3).unwrap().1.syntax.kind, MarkdownSyntax::Code);
        assert_eq!(d.line(5).unwrap().1.syntax.kind, MarkdownSyntax::Paragraph);
        assert_eq!(
            d.red()
                .leaves()
                .flat_map(|r| r.green().text().unwrap().to_vec())
                .collect::<Vec<_>>(),
            src
        );
        for (i, k) in MarkdownToken::ALL.iter().enumerate() {
            assert_eq!(i, k.id() as usize)
        }
    }
}
