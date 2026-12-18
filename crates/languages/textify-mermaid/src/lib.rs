//! Incremental Mermaid mindmap subset. Indentation counts UTF-16 units.
//!
//! A diagram may start with frontmatter, between two `---` lines. With the
//! `yaml` feature its lines are lexed as YAML. Without it they are `Literal`.
//! Each one is a row of its own, so the YAML's nesting is in the rows' levels
//! and not in the tree.
use textify_syntax::{Language, Lexer, Parser, Syntax, Token, TokenKind, TokenSink};
#[cfg(feature = "yaml")]
use textify_yaml::{YamlLexer, YamlParser, YamlSyntax, YamlToken};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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
    /// A `---` line that opens or closes frontmatter.
    Dashes,
    #[cfg(feature = "yaml")]
    Yaml(YamlToken),
}
use MermaidToken::*;
const OWN: [MermaidToken; 11] = [
    Label, Id, Open, Close, Indent, Unknown, Comment, Literal, Fence, Eol, Dashes,
];
#[cfg(feature = "yaml")]
const KINDS: [MermaidToken; OWN.len() + YamlToken::ALL.len()] = {
    let mut all = [Label; OWN.len() + YamlToken::ALL.len()];
    let mut i = 0;
    while i < all.len() {
        all[i] = if i < OWN.len() {
            OWN[i]
        } else {
            Yaml(YamlToken::ALL[i - OWN.len()])
        };
        i += 1
    }
    all
};
#[cfg(not(feature = "yaml"))]
const KINDS: [MermaidToken; OWN.len()] = OWN;
impl TokenKind for MermaidToken {
    const ALL: &'static [Self] = &KINDS;
    fn id(self) -> u16 {
        match self {
            Label => 0,
            Id => 1,
            Open => 2,
            Close => 3,
            Indent => 4,
            Unknown => 5,
            Comment => 6,
            Literal => 7,
            Fence => 8,
            Eol => 9,
            Dashes => 10,
            #[cfg(feature = "yaml")]
            Yaml(k) => OWN.len() as u16 + k.id(),
        }
    }
    fn is_literal(self, s: &[u16]) -> bool {
        match self {
            Indent => matches!(s, [9] | [9, 9]) || (s.len() <= 16 && s.iter().all(|&v| v == 32)),
            Open | Close | Fence | Eol | Dashes => true,
            #[cfg(feature = "yaml")]
            Yaml(k) => k.is_literal(s),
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
    /// A `---` line that opens or closes frontmatter.
    Delimiter,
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
/// What the lines after this one belong to.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Mode {
    /// Nothing yet. Frontmatter can open on the first line only.
    #[default]
    Start,
    Front(Front),
    /// Before the header. Blank lines, comments and directives can come first.
    Head,
    /// Inside a directive that opened with `%%{` before the header, until a
    /// line with `}%%`.
    Directive,
    /// After a `mindmap` header.
    Body,
    /// After any other header. Each line is kept as text.
    Text,
    /// Between two `~~~` lines.
    Literal,
}
#[derive(Clone, Copy)]
pub struct Mermaid;
#[derive(Clone, Copy)]
pub struct MermaidLexer;
#[derive(Clone, Copy)]
pub struct MermaidParser;
type Sink = TokenSink<MermaidToken>;

const HEADER: &[u8] = b"mindmap";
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

/// The whitespace Mermaid skips before the header, which is JavaScript's `\s`.
fn space(c: u16) -> bool {
    matches!(c, 9..=13 | 32 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}
fn closes_directive(s: &[u16]) -> bool {
    s.windows(3).any(|w| w == [125, 37, 37])
}

/// `---` alone on its line, as Mermaid needs it to open or close frontmatter.
fn delimiter(line: &[u16]) -> bool {
    line.strip_prefix(&[45; 3])
        .is_some_and(|rest| rest.iter().all(|&c| c == 32 || c == 9))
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
        mode: Mode,
        ready: bool,
        out: &mut Sink,
    ) -> Option<Syntax<MermaidSyntax>> {
        if mode != Mode::Body || !ready {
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
    type State = Mode;
    type Kind = MermaidToken;
    fn lex(self, src: &[u16], mode: &mut Mode, tokens: &mut Sink) {
        self.scan(src, mode, |k, w| tokens.emit(k, w))
    }
}
impl MermaidLexer {
    /// Map guest tokens directly into a host sink. Optional pieces may have width zero.
    pub fn scan(self, src: &[u16], mode: &mut Mode, mut emit: impl FnMut(MermaidToken, usize)) {
        let line = body(src);
        match *mode {
            Mode::Start | Mode::Front(_) if delimiter(line) => {
                *mode = if *mode == Mode::Start {
                    OPENED
                } else {
                    Mode::Head
                };
                emit(Dashes, line.len());
                return emit(Eol, src.len() - line.len());
            }
            #[cfg(feature = "yaml")]
            Mode::Front(mut yaml) => {
                YamlLexer.scan(src, &mut yaml, &mut |k, w| emit(Yaml(k), w));
                *mode = Mode::Front(yaml);
                return;
            }
            #[cfg(not(feature = "yaml"))]
            Mode::Front(()) => {
                emit(Literal, line.len());
                return emit(Eol, src.len() - line.len());
            }
            Mode::Text => {
                emit(Literal, line.len());
                return emit(Eol, src.len() - line.len());
            }
            Mode::Directive => {
                if closes_directive(line) {
                    *mode = Mode::Head
                }
                emit(Comment, line.len());
                return emit(Eol, src.len() - line.len());
            }
            Mode::Start | Mode::Head => {
                let i = line.iter().take_while(|&&c| c == 32 || c == 9).count();
                emit(Indent, i);
                let text = &line[i..];
                let rest = &text[text.iter().take_while(|&&c| space(c)).count()..];
                *mode = if rest.is_empty() {
                    emit(Literal, text.len());
                    Mode::Head
                } else if rest.starts_with(&[37, 37]) {
                    emit(Comment, text.len());
                    if rest.starts_with(&[37, 37, 123]) && !closes_directive(&rest[3..]) {
                        Mode::Directive
                    } else {
                        Mode::Head
                    }
                } else {
                    emit(Label, text.len());
                    if eq(rest, HEADER) {
                        Mode::Body
                    } else {
                        Mode::Text
                    }
                };
                return emit(Eol, src.len() - line.len());
            }
            Mode::Body | Mode::Literal => {}
        }
        let i = line.iter().take_while(|&&c| c == 32 || c == 9).count();
        emit(Indent, i);
        let text = &line[i..];
        if text == [126, 126, 126] {
            *mode = if *mode == Mode::Literal {
                Mode::Body
            } else {
                Mode::Literal
            };
            emit(Fence, 3)
        } else if *mode == Mode::Literal {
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
        _line: &[u16],
        tokens: impl Iterator<Item = Token<MermaidToken>>,
        ready: &mut bool,
    ) -> Syntax<MermaidSyntax> {
        let mut tokens = tokens.peekable();
        #[cfg(feature = "yaml")]
        if let Some(Yaml(_)) = tokens.peek().map(|t| t.kind) {
            let guest = YamlParser.classify(tokens.map(|t| {
                let Yaml(kind) = t.kind else {
                    unreachable!("frontmatter line mixed with diagram tokens")
                };
                Token {
                    kind,
                    width: t.width,
                }
            }));
            return Syntax {
                kind: MermaidSyntax::Yaml(guest.kind),
                level: guest.level,
            };
        }
        let indent = tokens
            .peek()
            .filter(|t| t.kind == Indent)
            .map_or(0, |t| t.width);
        let kind = match tokens
            .find(|t| t.kind != Indent && t.kind != Eol)
            .map(|t| t.kind)
        {
            None | Some(Comment | Literal | Fence) => MermaidSyntax::Trivia,
            Some(Dashes) => MermaidSyntax::Delimiter,
            // The lexer reads the first line with content as the header,
            // whatever diagram it names.
            _ if !*ready => {
                *ready = true;
                MermaidSyntax::Header
            }
            Some(Unknown) => MermaidSyntax::Error,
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
                    let (mut mode, mut ready) = (Mode::Body, true);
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
