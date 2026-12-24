//! ATX headings and triple-backtick fences at column zero, with optional guest parsing.
//!
//! A file may start with frontmatter, between two `---` lines. With the `yaml`
//! feature its lines are lexed as YAML. Without it they are `Code`.
#[cfg(feature = "mermaid")]
use textify_mermaid::{MermaidLexer, MermaidParser, MermaidSyntax, MermaidToken as M};
use textify_syntax::{Language, Lexer, Parser, Syntax, Token, TokenKind, TokenSink};
#[cfg(feature = "yaml")]
use textify_yaml::{YamlLexer, YamlParser, YamlSyntax, YamlToken as Y};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkdownToken {
    Text,
    Hashes,
    Eol,
    CodeFence,
    EndFence,
    Code,
    /// A `---` line that opens or closes frontmatter.
    Dashes,
    #[cfg(feature = "mermaid")]
    MermaidFence,
    #[cfg(feature = "mermaid")]
    Guest(M),
    #[cfg(feature = "yaml")]
    Yaml(Y),
}
use MarkdownToken::*;
const OWN: usize = 7 + cfg!(feature = "mermaid") as usize;
#[cfg(feature = "mermaid")]
const GUEST: usize = M::ALL.len();
#[cfg(not(feature = "mermaid"))]
const GUEST: usize = 0;
#[cfg(feature = "yaml")]
const YAML: usize = Y::ALL.len();
#[cfg(not(feature = "yaml"))]
const YAML: usize = 0;
const KINDS: [MarkdownToken; OWN + GUEST + YAML] = {
    let mut all = [Text; OWN + GUEST + YAML];
    all[1] = Hashes;
    all[2] = Eol;
    all[3] = CodeFence;
    all[4] = EndFence;
    all[5] = Code;
    all[6] = Dashes;
    #[cfg(feature = "mermaid")]
    {
        all[7] = MermaidFence;
        let mut i = 0;
        while i < GUEST {
            all[OWN + i] = Guest(M::ALL[i]);
            i += 1
        }
    }
    #[cfg(feature = "yaml")]
    {
        let mut i = 0;
        while i < YAML {
            all[OWN + GUEST + i] = Yaml(Y::ALL[i]);
            i += 1
        }
    }
    all
};
impl TokenKind for MarkdownToken {
    const ALL: &'static [Self] = &KINDS;
    fn id(self) -> u16 {
        match self {
            Text => 0,
            Hashes => 1,
            Eol => 2,
            CodeFence => 3,
            EndFence => 4,
            Code => 5,
            Dashes => 6,
            #[cfg(feature = "mermaid")]
            MermaidFence => 7,
            #[cfg(feature = "mermaid")]
            Guest(k) => OWN as u16 + k.id(),
            #[cfg(feature = "yaml")]
            Yaml(k) => (OWN + GUEST) as u16 + k.id(),
        }
    }
    fn is_literal(self, _s: &[u16]) -> bool {
        match self {
            Eol | Hashes | EndFence | Dashes => true,
            #[cfg(feature = "mermaid")]
            MermaidFence => true,
            #[cfg(feature = "mermaid")]
            Guest(k) => k.is_literal(_s),
            #[cfg(feature = "yaml")]
            Yaml(k) => k.is_literal(_s),
            _ => false,
        }
    }
    fn is_error(self) -> bool {
        match self {
            #[cfg(feature = "mermaid")]
            Guest(k) => k.is_error(),
            #[cfg(feature = "yaml")]
            Yaml(k) => k.is_error(),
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
    /// A `---` line that opens or closes frontmatter.
    Delimiter,
    #[cfg(feature = "mermaid")]
    Guest(MermaidSyntax),
    /// A line of frontmatter.
    #[cfg(feature = "yaml")]
    Yaml(YamlSyntax),
}
/// Where the YAML of frontmatter is.
#[cfg(feature = "yaml")]
pub type Front = textify_yaml::Mode;
#[cfg(not(feature = "yaml"))]
pub type Front = ();
// Not `Front::default()`: clippy rejects a unit value passed to a function,
// which is what that is without YAML.
#[cfg(feature = "yaml")]
const OPENED: Mode = Mode::Front(textify_yaml::Mode::Plain);
#[cfg(not(feature = "yaml"))]
const OPENED: Mode = Mode::Front(());
#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Nothing yet. Frontmatter can open on the first line only.
    #[default]
    Start,
    Front(Front),
    Prose,
    Code,
    #[cfg(feature = "mermaid")]
    Mermaid(textify_mermaid::LexerState),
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
    fn level(self, s: &Syntax<MarkdownSyntax>, before: Mode) -> Option<usize> {
        match s.kind {
            MarkdownSyntax::Fence => Some(s.level),
            MarkdownSyntax::Paragraph => Some(FENCE),
            // A blank line in a code block or in frontmatter stays there.
            MarkdownSyntax::Trivia if matches!(before, Mode::Start | Mode::Prose) => Some(FENCE),
            _ => None,
        }
    }
}
/// A guest's error with no width is syntax it is missing.
#[cfg(any(feature = "mermaid", feature = "yaml"))]
fn forward(out: &mut TokenSink<MarkdownToken>, kind: MarkdownToken, width: usize) {
    if width == 0 && kind.is_error() {
        out.missing(kind)
    } else {
        out.emit(kind, width)
    }
}
/// `---` alone on its line.
fn delimiter(line: &[u16]) -> bool {
    line.strip_prefix(&[45; 3])
        .is_some_and(|rest| rest.iter().all(|&c| c == 32 || c == 9))
}
impl Lexer for MarkdownLexer {
    type Kind = MarkdownToken;
    type State = Mode;
    #[cfg(feature = "mermaid")]
    fn end(self, mode: Mode) -> Option<MarkdownToken> {
        match mode {
            Mode::Mermaid(guest) => MermaidLexer.end(guest).map(Guest),
            _ => None,
        }
    }
    fn lex(self, src: &[u16], mode: &mut Mode, out: &mut TokenSink<MarkdownToken>) {
        let s = src
            .strip_suffix(&[13, 10])
            .or_else(|| src.strip_suffix(&[10]))
            .unwrap_or(src);
        match *mode {
            Mode::Start | Mode::Front(_) if delimiter(s) => {
                *mode = if *mode == Mode::Start {
                    OPENED
                } else {
                    Mode::Prose
                };
                out.emit(Dashes, s.len())
            }
            #[cfg(feature = "yaml")]
            Mode::Front(mut yaml) => {
                YamlLexer.scan(src, &mut yaml, &mut |k, w| forward(out, Yaml(k), w));
                *mode = Mode::Front(yaml);
                return;
            }
            #[cfg(not(feature = "yaml"))]
            Mode::Front(()) => out.emit(Code, s.len()),
            Mode::Start | Mode::Prose => {
                *mode = Mode::Prose;
                if s.starts_with(&[96; 3]) {
                    *mode = Mode::Code;
                    #[cfg(feature = "mermaid")]
                    if s.iter()
                        .copied()
                        .eq(b"```mermaid".iter().map(|&c| u16::from(c)))
                    {
                        *mode = Mode::Mermaid(Default::default());
                        out.emit(MermaidFence, s.len());
                    } else {
                        out.emit(CodeFence, s.len())
                    }
                    #[cfg(not(feature = "mermaid"))]
                    out.emit(CodeFence, s.len());
                } else {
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
            // The host looks for the end of a fence before its guest sees the line.
            _ if s == [96; 3] => {
                if let Some(kind) = self.end(*mode) {
                    out.missing(kind);
                }
                *mode = Mode::Prose;
                out.emit(EndFence, s.len());
            }
            Mode::Code => out.emit(Code, s.len()),
            #[cfg(feature = "mermaid")]
            Mode::Mermaid(mut guest) => {
                MermaidLexer.scan(src, &mut guest, |k, w| forward(out, Guest(k), w));
                *mode = Mode::Mermaid(guest);
                return;
            }
        }
        out.emit(Eol, src.len() - s.len())
    }
}
// A heading's level is its number of `#`, up to 6. An opening fence is below
// them, and its closing fence and a diagram's own levels are inside it.
const FENCE: usize = 7;
const INSIDE: usize = 8;
impl Parser for MarkdownParser {
    type Token = MarkdownToken;
    type Kind = MarkdownSyntax;
    type State = ();
    fn parse(self, _: &[u16], t: &[Token<MarkdownToken>], _: &mut ()) -> Syntax<MarkdownSyntax> {
        use MarkdownSyntax as N;
        // A closing fence may carry a missing guest token at its start.
        let first = t.iter().find(|t| t.width > 0).unwrap();
        let fence = |level| Syntax {
            kind: N::Fence,
            level,
        };
        let kind = match first.kind {
            CodeFence => return fence(FENCE),
            #[cfg(feature = "mermaid")]
            MermaidFence => return fence(FENCE),
            EndFence => return fence(INSIDE),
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
                let guest = MermaidParser.classify(mapped);
                return Syntax {
                    kind: N::Guest(guest.kind),
                    level: guest.level,
                };
            }
            #[cfg(feature = "yaml")]
            Yaml(_) => {
                let guest = YamlParser.classify(t.iter().map(|t| {
                    let Yaml(kind) = t.kind else {
                        unreachable!("frontmatter line mixed with host tokens")
                    };
                    Token {
                        kind,
                        width: t.width,
                    }
                }));
                return Syntax {
                    kind: N::Yaml(guest.kind),
                    level: guest.level,
                };
            }
            Hashes => {
                return Syntax {
                    kind: N::Heading,
                    level: t[0].width,
                };
            }
            Dashes => N::Delimiter,
            Code => N::Code,
            Eol => N::Trivia,
            Text => N::Paragraph,
        };
        Syntax { kind, level: 0 }
    }
    fn branch(self, s: &Syntax<MarkdownSyntax>) -> Option<usize> {
        match s.kind {
            MarkdownSyntax::Heading => Some(s.level),
            MarkdownSyntax::Fence if s.level == FENCE => Some(FENCE),
            #[cfg(feature = "mermaid")]
            MarkdownSyntax::Guest(kind) => MermaidParser
                .branch(&Syntax {
                    kind,
                    level: s.level,
                })
                .map(|level| INSIDE + level),
            _ => None,
        }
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
    }
}
