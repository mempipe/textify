//! Incremental Mermaid mindmap, Gantt, sequence diagram and flowchart subsets. Indentation
//! counts UTF-16 units.
//!
//! A diagram may start with frontmatter, between two `---` lines. With the
//! `yaml` feature its lines are lexed as YAML. Without it they are `Literal`.
//! Each one is a row of its own, so the YAML's nesting is in the rows' levels
//! and not in the tree.
use textify_syntax::{Language, Lexer, Place, Syntax, Token, TokenKind, TokenSink};
#[cfg(feature = "yaml")]
use textify_yaml::{YamlSyntax, YamlToken};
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
    /// A task that `after` or `until` names, or a participant that a statement uses.
    Reference,
    /// A directive's keyword, or one inside a statement, such as `after`.
    Keyword,
    /// A directive's value, or the text of a section or a block.
    Value,
    /// The `section` keyword, or the one that starts the next part of a block,
    /// such as `else`.
    Section,
    /// What ends a statement when another can follow on the line: a `;`, or a
    /// `#` in a Gantt chart.
    Separator,
    MissingName,
    MissingColon,
    MissingId,
    MissingStart,
    MissingEnd,
    /// `after` or `until` with no task, or a statement without a participant.
    MissingTarget,
    MissingValue,
    /// Text Mermaid rejects.
    Unexpected,
    MissingClose,
    MissingLabel,
    MissingDelimiter,
    /// The line that says which diagram this is.
    Header,
    /// `participant` or `actor`, and `create` before one.
    Participant,
    /// The `note` keyword.
    Note,
    /// The keyword that opens a block, such as `loop` or `subgraph`.
    Block,
    Arrow,
    /// A `+`, `-` or `()` beside an arrow, the `@` after a link's ID, a `&` between
    /// nodes, or the `|` after a node's property.
    Mark,
    MissingArrow,
    /// The `end` of a block.
    BlockEnd,
    /// The ID of a flowchart's node, where a line of nodes and links has it.
    Node,
    #[cfg(feature = "yaml")]
    Yaml(YamlToken),
}
use MermaidToken::*;
const OWN: [MermaidToken; 43] = [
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
    Header,
    Participant,
    Note,
    Block,
    Arrow,
    Mark,
    MissingArrow,
    BlockEnd,
    Node,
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
            Header => 34,
            Participant => 35,
            Note => 36,
            Block => 37,
            Arrow => 38,
            Mark => 39,
            MissingArrow => 40,
            BlockEnd => 41,
            Node => 42,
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
            | Separator | Participant | Note | Block | BlockEnd | Arrow | Mark => true,
            #[cfg(feature = "yaml")]
            Yaml(k) => k.is_literal(s),
            k => k.is_error(),
        }
    }
    fn is_error(self) -> bool {
        match self {
            MissingName | MissingColon | MissingId | MissingStart | MissingEnd | MissingTarget
            | MissingValue | Unexpected | MissingClose | MissingLabel | MissingDelimiter
            | MissingArrow => true,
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
    /// A Gantt section, or the next part of a block in a sequence diagram. The
    /// lines below it belong to it, up to the next one.
    Section,
    /// A line of Gantt tasks, usually one.
    Task,
    Directive,
    Participant,
    /// A line of messages, usually one.
    Message,
    Note,
    /// A line that starts by opening or closing a block.
    Block,
    /// A line of a flowchart's nodes and the links between them.
    Nodes,
    /// A line of frontmatter.
    #[cfg(feature = "yaml")]
    Yaml(YamlSyntax),
}
/// Where the YAML of frontmatter is.
#[cfg(feature = "yaml")]
pub type Front = textify_yaml::State;
#[cfg(not(feature = "yaml"))]
pub type Front = ();
// Not `Front::default()`: clippy rejects a unit value passed to a function,
// which is what that is without YAML.
#[cfg(feature = "yaml")]
const OPENED: LexerState = LexerState::Front(textify_yaml::State::START);
#[cfg(not(feature = "yaml"))]
const OPENED: LexerState = LexerState::Front(());

/// What the lines after this one belong to.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LexerState {
    /// Nothing yet. Frontmatter can open on the first line only.
    #[default]
    Start,
    Front(Front),
    /// After an unsupported header. Each line is kept as text.
    Text,
    Content(Mode),
    /// The suspended mode and the part of the directive to read next.
    Directive(Mode, DirectivePart),
    /// After a `sequenceDiagram` header.
    Sequence(Sequence),
    /// After the header of a flowchart.
    Flow(Flow),
}
impl LexerState {
    /// How many blocks are open, in a diagram that has them.
    fn depth(&self) -> Option<usize> {
        match self {
            Self::Sequence(state) => Some(state.depth()),
            Self::Flow(state) => Some(state.depth()),
            _ => None,
        }
    }
}

/// Whitespace around the directive name, colon and argument can include newlines.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectivePart {
    Name,
    AfterName,
    Argument,
    Body,
    Close,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Before the header. Blank lines, comments and directives can come first.
    Head,
    /// After a `mindmap` header.
    Body,
    /// Inside a quoted mindmap label.
    Quote(Quote),
    /// Inside a mindmap icon value.
    Icon,
    /// After a `gantt` header.
    Gantt,
    /// Inside a Gantt `accDescr {`, until a `}` in the description text.
    Description,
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

mod flow;
mod gantt;
mod mindmap;
mod sequence;
pub use flow::Flow;
use gantt::GANTT;
use sequence::SEQUENCE;
pub use sequence::Sequence;
#[derive(Clone, Copy)]
pub struct Mermaid;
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
fn trimmed(s: &[u16]) -> usize {
    s.len() - s.iter().rev().take_while(|&&c| space(c)).count()
}
/// A word boundary after the first `n` units, as `\b` in JavaScript.
fn boundary(s: &[u16], n: usize) -> bool {
    s.get(n)
        .is_none_or(|&c| !(c < 128 && (c as u8).is_ascii_alphanumeric() || c == 95))
}
const DIRECTIVE: &[u16] = &[37, 37, 123];
const DIRECTIVE_END: &[u16] = &[125, 37, 37];

fn word_len(s: &[u16]) -> usize {
    s.iter()
        .take_while(|&&c| matches!(c, 48..=57 | 65..=90 | 95 | 97..=122))
        .count()
}

enum Scan<'a> {
    /// The directive continues on the next line, from this part.
    Open(DirectivePart),
    /// What follows a closed directive.
    Closed(&'a [u16]),
    /// What follows a word argument without `}%%`.
    Word(&'a [u16]),
    Unnamed,
}

/// Reads one directive after its `%%{`, or the rest of one from `part`.
fn scan_directive(mut s: &[u16], mut part: DirectivePart) -> Scan<'_> {
    use DirectivePart::*;
    let mut closed = false;
    loop {
        if part != Body {
            s = &s[spaces(s)..];
        }
        if s.is_empty() {
            return Scan::Open(part);
        }
        match part {
            Name => {
                let n = word_len(s);
                if n == 0 {
                    return Scan::Unnamed;
                }
                s = &s[n..];
                part = AfterName;
            }
            AfterName => {
                s = s.strip_prefix(&[58]).unwrap_or(s);
                part = Argument;
            }
            Argument => {
                let n = word_len(s);
                s = &s[n..];
                part = if n == 0 { Body } else { Close };
            }
            Body => {
                // Mermaid's body pattern admits newlines but JavaScript's
                // dot stops at a Unicode line or paragraph separator.
                let Some(end) = (0..s.len()).find(|&i| {
                    s[i..].starts_with(DIRECTIVE_END) || matches!(s[i], 0x2028 | 0x2029)
                }) else {
                    return Scan::Open(Body);
                };
                s = &s[end..];
                closed = true;
                part = Close;
            }
            Close => {
                return match s.strip_prefix(DIRECTIVE_END) {
                    Some(rest) => Scan::Closed(&rest[spaces(rest)..]),
                    None if closed => Scan::Closed(s),
                    None => Scan::Word(s),
                };
            }
        }
    }
}

/// Reads the directives at the start of a line. If they make it a comment,
/// returns the next state and the text after them.
// Mermaid removes a word argument even without `}%%`. In `end"]` the
// quote still closes the label. Return None to let that mode read the line.
fn directive(mut s: &[u16], mode: Mode, mut part: DirectivePart) -> Option<(LexerState, &[u16])> {
    use LexerState::*;
    // Before the header only `}%%` ends a directive that starts its line. One
    // that opens later, which the caller finds, can end after a word argument.
    if mode == Mode::Head && part != DirectivePart::Close {
        let end = s
            .windows(DIRECTIVE_END.len())
            .position(|w| w == DIRECTIVE_END);
        return Some(match end {
            Some(i) => (Content(mode), &s[i + DIRECTIVE_END.len()..]),
            None => (Directive(mode, DirectivePart::Body), &[]),
        });
    }
    // A second opener may have no name. Keep the row a comment if the
    // first directive already accounted for it.
    let mut fallback = None;
    loop {
        s = match scan_directive(s, part) {
            Scan::Open(part) => return Some((Directive(mode, part), &[])),
            Scan::Unnamed => return fallback,
            Scan::Closed(rest) => {
                fallback = Some((Content(mode), rest));
                rest
            }
            Scan::Word(rest) => {
                let comment = match mode {
                    Mode::Body => rest.starts_with(&[37, 37]),
                    Mode::Gantt => gantt::comment(rest),
                    // In a label or icon, the same suffix can still hold
                    // its closer.
                    _ => false,
                };
                if comment {
                    fallback = Some((Content(mode), rest));
                }
                rest
            }
        };
        let Some(next) = s.strip_prefix(DIRECTIVE) else {
            return fallback;
        };
        s = next;
        part = DirectivePart::Name;
    }
}

/// Where a directive that continues on the next line opens.
fn open_directive(line: &[u16]) -> Option<(usize, DirectivePart)> {
    // Most lines have no `%`. This loop is vectorized. Searching each line for
    // the whole opener made opening a chart 5% slower.
    if !line.iter().fold(false, |found, &c| found | (c == 37)) {
        return None;
    }
    let mut s = line;
    loop {
        s = &s[s.windows(DIRECTIVE.len()).position(|w| w == DIRECTIVE)?..];
        let at = line.len() - s.len();
        s = &s[DIRECTIVE.len()..];
        match scan_directive(s, DirectivePart::Name) {
            Scan::Open(part) => return Some((at, part)),
            Scan::Closed(rest) | Scan::Word(rest) => s = rest,
            Scan::Unnamed => {}
        }
    }
}

/// `---` alone on its line, as Mermaid needs it to open or close frontmatter.
fn delimiter(line: &[u16]) -> bool {
    line.strip_prefix(&[45; 3])
        .is_some_and(|rest| rest.iter().copied().all(space))
}

impl Language for Mermaid {
    type Token = MermaidToken;
    type Syntax = MermaidSyntax;
    type Lexer = Self;
    fn lexer(self) -> Self {
        self
    }
    fn parse(self, _: &[u16], tokens: &[Token<MermaidToken>]) -> Syntax<MermaidSyntax> {
        self.classify(tokens.iter().copied())
    }
    fn place(self, s: &Syntax<MermaidSyntax>, before: &LexerState, after: &LexerState) -> Place {
        // Each topic of a mindmap comes here, and needs no depth.
        if s.kind == MermaidSyntax::Item {
            return Place::Opens(s.level);
        }
        match (s.kind, before.depth(), after.depth()) {
            (_, Some(before), after) => sequence::place(s, before, after),
            // A block can open on the header's line.
            (_, None, after @ Some(_)) => sequence::place(s, 0, after),
            (MermaidSyntax::Section, ..) => Place::Opens(0),
            _ => Place::Stays,
        }
    }
}
impl Lexer for Mermaid {
    type State = LexerState;
    type Kind = MermaidToken;
    fn end(self, &state: &LexerState) -> Option<MermaidToken> {
        use LexerState::*;
        match state {
            Front(_) => Some(MissingDelimiter),
            Content(mode) | Directive(mode, _) => match mode {
                // Without a complete tag Mermaid may read the attribute opener
                // as the end of the label, as in a["<b title="].
                Mode::Quote(Quote::Attribute | Quote::PendingTag) => None,
                Mode::Quote(_) | Mode::Icon => Some(MissingClose),
                _ => None,
            },
            Sequence(state) if state.unclosed() => Some(MissingClose),
            Flow(state) => state.end(),
            Start | Text | Sequence(_) => None,
        }
    }
    fn lex(self, src: &[u16], state: &mut LexerState, tokens: &mut Sink) {
        self.scan(src, state, |k, w| match w == 0 && k.is_error() {
            true => tokens.missing(k),
            false => tokens.emit(k, w),
        })
    }
}
impl Mermaid {
    /// Map guest tokens directly into a host sink. Optional pieces may have
    /// width zero. An error with width zero is missing syntax.
    pub fn scan(
        self,
        src: &[u16],
        state: &mut LexerState,
        mut emit: impl FnMut(MermaidToken, usize),
    ) {
        use LexerState::*;
        let line = body(src);
        let mut text = line;
        // After a directive's last line, the rest stays in its comment.
        let mut hidden = false;
        let mode = match *state {
            Start | Front(_) if delimiter(line) => {
                #[cfg(feature = "yaml")]
                if let Front(yaml) = state
                    && let Some(kind) = textify_yaml::Yaml.end(yaml)
                {
                    emit(Yaml(kind), 0)
                }
                *state = if *state == Start {
                    OPENED
                } else {
                    Content(Mode::Head)
                };
                emit(Dashes, line.len());
                return emit(Eol, src.len() - line.len());
            }
            // A lone CR can hide the closing delimiter inside this row.
            // Keep the rest opaque rather than reporting a false EOF error.
            Front(_) if line.contains(&13) && line.split(|&c| c == 13).any(delimiter) => {
                *state = Text;
                emit(Literal, line.len());
                return emit(Eol, src.len() - line.len());
            }
            #[cfg(feature = "yaml")]
            Front(mut yaml) => {
                textify_yaml::Yaml.scan(src, &mut yaml, &mut |k, w| emit(Yaml(k), w));
                *state = Front(yaml);
                return;
            }
            #[cfg(not(feature = "yaml"))]
            Front(()) => {
                emit(Literal, line.len());
                return emit(Eol, src.len() - line.len());
            }
            Text => {
                emit(Literal, line.len());
                return emit(Eol, src.len() - line.len());
            }
            Sequence(sequence) => {
                *state = sequence::line(line, sequence, &mut emit);
                return emit(Eol, src.len() - line.len());
            }
            Flow(flow) => {
                *state = flow::line(line, flow, &mut emit);
                return emit(Eol, src.len() - line.len());
            }
            Directive(resume, part) => {
                if let Some((next, rest)) = directive(line, resume, part) {
                    emit(Comment, line.len());
                    if next != Content(resume) {
                        *state = next;
                        return emit(Eol, src.len() - line.len());
                    }
                    text = rest;
                    hidden = true;
                }
                resume
            }
            Start => Mode::Head,
            Content(mode) => mode,
        };
        let open = match mode {
            Mode::Literal => None,
            // `content` reads a directive that starts its line.
            _ => open_directive(text).filter(|&(at, _)| hidden || at > spaces(text)),
        };
        let end = open.map_or(text.len(), |(at, _)| at);
        *state = match mode {
            // Hidden text can close a label, an icon or a description that is
            // already open. It cannot start a statement.
            Mode::Head | Mode::Body | Mode::Gantt | Mode::Literal if hidden => Content(mode),
            _ => content(&text[..end], mode, &mut |k, w| {
                if !hidden {
                    emit(k, w)
                }
            }),
        };
        if let Some((at, part)) = open {
            if !hidden {
                emit(Comment, text.len() - at);
            }
            *state = match *state {
                Content(mode) | Directive(mode, _) => Directive(mode, part),
                Sequence(sequence) => Sequence(sequence.in_directive()),
                Flow(flow) => Flow(flow.in_directive()),
                state => state,
            }
        }
        emit(Eol, src.len() - line.len());
    }
}

/// Reads a line of a diagram whose lines hold several statements.
struct Reader<'a, 'e, S> {
    s: &'a [u16],
    state: S,
    emit: &'e mut dyn FnMut(MermaidToken, usize),
}
// Inlined, the first four functions add 6 KB to every Wasm module with Mermaid.
impl<'a, 'e, S> Reader<'a, 'e, S> {
    fn new(s: &'a [u16], state: S, emit: &'e mut dyn FnMut(MermaidToken, usize)) -> Self {
        Self { s, state, emit }
    }
    #[inline(never)]
    fn take(&mut self, kind: MermaidToken, width: usize) {
        (self.emit)(kind, width);
        self.s = &self.s[width..]
    }
    fn missing(&mut self, kind: MermaidToken) {
        (self.emit)(kind, 0)
    }
    #[inline(never)]
    fn space(&mut self) {
        self.take(Space, spaces(self.s))
    }
    /// Text of a width that can end with space, if there is any.
    #[inline(never)]
    fn text(&mut self, kind: MermaidToken, width: usize) {
        if width > 0 {
            self.take(kind, trimmed(&self.s[..width]));
            self.space()
        }
    }
}

/// What follows this word, in the same case.
fn after<'a>(s: &'a [u16], word: &[u8]) -> Option<&'a [u16]> {
    let (start, rest) = s.split_at_checked(word.len())?;
    eq(start, word).then_some(rest)
}

fn content(line: &[u16], mode: Mode, emit: &mut dyn FnMut(MermaidToken, usize)) -> LexerState {
    use LexerState::*;
    let leading = spaces(line);
    let text = &line[leading..];
    let indent = if mode == Mode::Head {
        line.iter().take_while(|&&c| c == 32 || c == 9).count()
    } else {
        leading
    };
    if mode != Mode::Literal
        && let Some(rest) = text.strip_prefix(DIRECTIVE)
        && let Some((next, _)) = directive(rest, mode, DirectivePart::Name)
    {
        emit(Indent, indent);
        emit(Comment, line.len() - indent);
        return next;
    }
    match mode {
        Mode::Head => {
            let width = line.len() - indent;
            if let Some(rest) = after(text, SEQUENCE)
                && boundary(rest, 0)
            {
                emit(Space, indent);
                emit(Header, width - rest.len());
                return sequence::header(rest, emit);
            }
            if let Some(n) = flow::keyword(text) {
                emit(Space, indent);
                emit(Header, width - text.len() + n);
                return flow::header(&text[n..], emit);
            }
            emit(Indent, indent);
            if text.is_empty() {
                emit(Literal, width);
                return Content(Mode::Head);
            }
            if text.starts_with(&[37, 37]) {
                emit(Comment, width);
                return Content(Mode::Head);
            }
            emit(Header, width);
            if eq(text, MINDMAP) {
                Content(Mode::Body)
            } else if after(text, GANTT).is_some_and(|rest| rest.iter().all(|&c| space(c))) {
                Content(Mode::Gantt)
            } else {
                Text
            }
        }
        Mode::Gantt => {
            emit(Indent, indent);
            Content(gantt::line(text, emit))
        }
        Mode::Description => {
            emit(Literal, line.len());
            // Mermaid strips full-line %% comments before Gantt parsing,
            // but leaves a nameless opener like %%{} in the description.
            let comment = text.starts_with(&[37, 37]) && !text.starts_with(DIRECTIVE);
            Content(if !comment && text.contains(&125) {
                Mode::Gantt
            } else {
                mode
            })
        }
        Mode::Body | Mode::Literal | Mode::Quote(_) | Mode::Icon => {
            Content(mindmap::line(line, indent, mode, emit))
        }
    }
}

impl Mermaid {
    /// Allows host languages to reuse the guest parser over mapped token kinds.
    pub fn classify(
        self,
        tokens: impl Iterator<Item = Token<MermaidToken>>,
    ) -> Syntax<MermaidSyntax> {
        // What the frontmatter is missing can come before the line that closes it.
        #[cfg(feature = "yaml")]
        let tokens = tokens.skip_while(|t| t.width == 0 && matches!(t.kind, Yaml(_)));
        let mut tokens = tokens.peekable();
        #[cfg(feature = "yaml")]
        if let Some(Yaml(_)) = tokens.peek().map(|t| t.kind) {
            let guest = textify_yaml::Yaml.classify(tokens.map(|t| {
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
                // A statement can start after a `;`, or without its first node.
                Space | Separator | MissingId => {}
                kind => {
                    first = Some(kind);
                    break;
                }
            }
        }
        let kind = match first {
            None | Some(Comment | Literal | Fence | Close) => MermaidSyntax::Trivia,
            Some(Dashes) => MermaidSyntax::Delimiter,
            Some(Header) => MermaidSyntax::Header,
            Some(Unexpected) => MermaidSyntax::Error,
            Some(Section) => MermaidSyntax::Section,
            Some(Keyword) => MermaidSyntax::Directive,
            // A Gantt line may start with any of its parts.
            Some(Label | Id | Open | Unknown) => MermaidSyntax::Item,
            Some(MermaidToken::Participant) => MermaidSyntax::Participant,
            Some(MermaidToken::Note) => MermaidSyntax::Note,
            Some(Block | BlockEnd) => MermaidSyntax::Block,
            Some(Node | Arrow) => MermaidSyntax::Nodes,
            Some(Reference | MissingTarget) => MermaidSyntax::Message,
            _ => MermaidSyntax::Task,
        };
        // Lines of a diagram with blocks have no `Indent`.
        let level = match kind {
            MermaidSyntax::Item | MermaidSyntax::Task => indent,
            _ => {
                let first = first.filter(|&kind| kind != Section);
                indent + sequence::level(first.into_iter().chain(tokens.map(|t| t.kind)))
            }
        };
        Syntax { kind, level }
    }
}
