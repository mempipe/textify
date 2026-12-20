//! Incremental Mermaid mindmap and Gantt subsets. Indentation counts UTF-16
//! units.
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
    /// A Gantt task's name.
    Name,
    Colon,
    Comma,
    /// Space inside a statement.
    Space,
    /// `active`, `done`, `crit`, `milestone` or `vert`.
    Tag,
    Start,
    End,
    /// A task that `after` or `until` names.
    Reference,
    /// A directive's keyword, or `after` and `until`.
    Keyword,
    /// A directive's value, or a section's name.
    Value,
    /// The `section` keyword.
    Section,
    /// A `;` or `#` that ends a task's data. Another task follows.
    Separator,
    MissingName,
    MissingColon,
    MissingId,
    MissingStart,
    MissingEnd,
    /// `after` or `until` with no task.
    MissingTarget,
    MissingValue,
    /// Text Mermaid rejects.
    Unexpected,
    MissingClose,
    MissingLabel,
    MissingDelimiter,
    #[cfg(feature = "yaml")]
    Yaml(YamlToken),
}
use MermaidToken::*;
const OWN: [MermaidToken; 34] = [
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
    Dashes,
    Name,
    Colon,
    Comma,
    Space,
    Tag,
    Start,
    End,
    Reference,
    Keyword,
    Value,
    Section,
    Separator,
    MissingName,
    MissingColon,
    MissingId,
    MissingStart,
    MissingEnd,
    MissingTarget,
    MissingValue,
    Unexpected,
    MissingClose,
    MissingLabel,
    MissingDelimiter,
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
            Name => 11,
            Colon => 12,
            Comma => 13,
            Space => 14,
            Tag => 15,
            Start => 16,
            End => 17,
            Reference => 18,
            Keyword => 19,
            Value => 20,
            Section => 21,
            Separator => 22,
            MissingName => 23,
            MissingColon => 24,
            MissingId => 25,
            MissingStart => 26,
            MissingEnd => 27,
            MissingTarget => 28,
            MissingValue => 29,
            Unexpected => 30,
            MissingClose => 31,
            MissingLabel => 32,
            MissingDelimiter => 33,
            #[cfg(feature = "yaml")]
            Yaml(k) => OWN.len() as u16 + k.id(),
        }
    }
    fn is_literal(self, s: &[u16]) -> bool {
        match self {
            Indent | Space => {
                matches!(s, [9] | [9, 9]) || (s.len() <= 16 && s.iter().all(|&v| v == 32))
            }
            Open | Close | Fence | Eol | Dashes | Colon | Comma | Tag | Keyword | Section
            | Separator => true,
            #[cfg(feature = "yaml")]
            Yaml(k) => k.is_literal(s),
            k => k.is_error(),
        }
    }
    fn is_error(self) -> bool {
        match self {
            MissingName | MissingColon | MissingId | MissingStart | MissingEnd | MissingTarget
            | MissingValue | Unexpected | MissingClose | MissingLabel | MissingDelimiter => true,
            #[cfg(feature = "yaml")]
            Yaml(k) => k.is_error(),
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
    /// A Gantt section. The lines below it belong to it, up to the next one.
    Section,
    /// A line of Gantt tasks, usually one.
    Task,
    Directive,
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
    /// Inside a quoted mindmap label.
    Quote(Quote),
    /// Inside a mindmap icon value.
    Icon,
    /// After a `gantt` header.
    Gantt,
    /// Inside a Gantt `accDescr {`, until a line with `}`.
    Description,
    /// After any other header. Each line is kept as text.
    Text,
    /// Between two `~~~` lines.
    Literal,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Quote {
    Plain,
    /// Inside a tag in an ordinary quoted description.
    Tag,
    /// A possible attribute has opened, but the tag has not ended.
    Attribute,
    /// A quote pair still needs a closing `>` to confirm the tag.
    PendingTag,
    Markdown,
}

mod gantt;
mod mindmap;
use gantt::GANTT;
#[derive(Clone, Copy)]
pub struct Mermaid;
#[derive(Clone, Copy)]
pub struct MermaidLexer;
#[derive(Clone, Copy)]
pub struct MermaidParser;
type Sink = TokenSink<MermaidToken>;

const MINDMAP: &[u8] = b"mindmap";
fn eq(s: &[u16], ascii: &[u8]) -> bool {
    s.iter().copied().eq(ascii.iter().map(|&x| u16::from(x)))
}
// Inlined, it is unrolled for each keyword, which adds 5 KB to every Wasm
// module with Mermaid.
#[inline(never)]
fn starts(s: &[u16], word: &[u8]) -> bool {
    s.len() >= word.len()
        && s.iter()
            .zip(word)
            .all(|(&c, &w)| c < 128 && (c as u8).eq_ignore_ascii_case(&w))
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
fn spaces(s: &[u16]) -> usize {
    s.iter().take_while(|&&c| space(c)).count()
}
fn closes_directive(s: &[u16]) -> bool {
    s.windows(3).any(|w| w == [125, 37, 37])
}

/// `---` alone on its line, as Mermaid needs it to open or close frontmatter.
fn delimiter(line: &[u16]) -> bool {
    line.strip_prefix(&[45; 3])
        .is_some_and(|rest| rest.iter().copied().all(space))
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
}
impl Lexer for MermaidLexer {
    type State = Mode;
    type Kind = MermaidToken;
    fn end(self, mode: Mode) -> Option<MermaidToken> {
        match mode {
            Mode::Front(_) => Some(MissingDelimiter),
            // Without a complete tag Mermaid may read the attribute opener
            // as the end of the label, as in a["<b title="].
            Mode::Quote(Quote::Attribute | Quote::PendingTag) => None,
            Mode::Quote(_) | Mode::Icon => Some(MissingClose),
            _ => None,
        }
    }
    fn lex(self, src: &[u16], mode: &mut Mode, tokens: &mut Sink) {
        self.scan(src, mode, |k, w| match w == 0 && k.is_error() {
            true => tokens.missing(k),
            false => tokens.emit(k, w),
        })
    }
}
impl MermaidLexer {
    /// Map guest tokens directly into a host sink. Optional pieces may have
    /// width zero. An error with width zero is missing syntax.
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
            // A lone CR can hide the closing delimiter inside this row.
            // Keep the rest opaque rather than reporting a false EOF error.
            Mode::Front(_) if line.contains(&13) && line.split(|&c| c == 13).any(delimiter) => {
                *mode = Mode::Text;
                emit(Literal, line.len());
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
            Mode::Gantt => {
                *mode = gantt::line(line, &mut emit);
                return emit(Eol, src.len() - line.len());
            }
            Mode::Description => {
                if line.contains(&125) {
                    *mode = Mode::Gantt
                }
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
                let rest = &text[spaces(text)..];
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
                    if eq(rest, MINDMAP) {
                        Mode::Body
                    } else if rest.get(..GANTT.len()).is_some_and(|w| eq(w, GANTT))
                        && rest[GANTT.len()..].iter().all(|&c| space(c))
                    {
                        Mode::Gantt
                    } else {
                        Mode::Text
                    }
                };
                return emit(Eol, src.len() - line.len());
            }
            Mode::Body | Mode::Literal | Mode::Quote(_) | Mode::Icon => {
                *mode = mindmap::line(line, *mode, &mut emit);
            }
        }
        emit(Eol, src.len() - line.len());
    }
}
impl Parser for MermaidParser {
    type State = bool;
    type Token = MermaidToken;
    type Kind = MermaidSyntax;
    fn branch(self, s: &Syntax<MermaidSyntax>) -> Option<usize> {
        match s.kind {
            MermaidSyntax::Item => Some(s.level),
            MermaidSyntax::Section => Some(0),
            _ => None,
        }
    }
    fn parse(
        self,
        _: &[u16],
        tokens: &[Token<MermaidToken>],
        ready: &mut bool,
    ) -> Syntax<MermaidSyntax> {
        self.classify(tokens.iter().copied(), ready)
    }
}
impl MermaidParser {
    /// Allows host languages to reuse the guest parser over mapped token kinds.
    pub fn classify(
        self,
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
        let mut indent = 0;
        let mut first = None;
        while let Some(t) = tokens.next() {
            match t.kind {
                Indent => indent = t.width,
                Eol => break,
                // An empty icon is a directive only if no statement follows.
                Keyword if tokens.next_if(|t| t.kind == Close).is_some() => first = Some(Keyword),
                Space | Comment if first.is_some() => break,
                kind => {
                    first = Some(kind);
                    break;
                }
            }
        }
        let kind = match first {
            None | Some(Comment | Literal | Fence | Close) => MermaidSyntax::Trivia,
            Some(Dashes) => MermaidSyntax::Delimiter,
            // The lexer reads the first line with content as the header,
            // whatever diagram it names.
            _ if !*ready => {
                *ready = true;
                MermaidSyntax::Header
            }
            Some(Unexpected) => MermaidSyntax::Error,
            Some(Section) => MermaidSyntax::Section,
            Some(Keyword) => MermaidSyntax::Directive,
            // A Gantt line may start with any of its parts.
            Some(Label | Id | Open | Unknown) => MermaidSyntax::Item,
            _ => MermaidSyntax::Task,
        };
        Syntax {
            kind,
            level: indent,
        }
    }
}
