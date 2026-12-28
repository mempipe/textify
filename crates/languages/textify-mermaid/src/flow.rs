//! Flowcharts, read as Mermaid 13.0.0's lexer reads them. Its keywords have one
//! case, and can't be a node's ID. Text without quotes ends on its line here, so
//! that a shape someone is typing doesn't take the lines below.
use super::{
    DIRECTIVE, DIRECTIVE_END, LexerState, MermaidToken, MermaidToken::*, Reader, after, boundary,
    open_directive, space, spaces, trimmed,
};

const HEADERS: [&[u8]; 3] = [b"flowchart-elk", b"flowchart", b"graph"];
const DIRECTIONS: [&[u8]; 6] = [b"LR", b"RL", b"TB", b"BT", b"TD", b"BR"];
/// The words that Mermaid doesn't read as a node.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Word {
    Subgraph,
    End,
    Class,
    ClassDef,
    Style,
    LinkStyle,
    Click,
    /// Only at the start of a statement, with a direction after it.
    Direction,
    /// `accTitle` or `accDescr`, there and when a `:` or a `{` follows.
    Accessible,
    /// One that can be in a subgraph's name.
    Graph,
    Other,
}
const WORDS: [(&[u8], Word); 17] = [
    (b"subgraph", Word::Subgraph),
    (b"end", Word::End),
    (b"class", Word::Class),
    (b"classDef", Word::ClassDef),
    (b"style", Word::Style),
    (b"linkStyle", Word::LinkStyle),
    (b"interpolate", Word::Other),
    (b"flowchart", Word::Graph),
    (b"graph", Word::Graph),
    (b"swimlane-beta", Word::Graph),
    (b"_self", Word::Other),
    (b"_blank", Word::Other),
    (b"_parent", Word::Other),
    (b"_top", Word::Other),
    (b"click", Word::Click),
    (b"href", Word::Other),
    (b"call", Word::Other),
];

/// What a line of a flowchart starts in: how many subgraphs are open, and what else.
/// Each line of a note keeps two of these inside its own state, where only two bytes
/// are free.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Flow([u8; 2]);
/// The same, to work with.
#[derive(Clone, Copy)]
struct Open {
    depth: u8,
    within: Within,
    /// Whether a directive goes on, until its `}%%`.
    directive: bool,
}
impl From<Open> for Flow {
    fn from(open: Open) -> Self {
        let within = match open.within {
            Within::Statements(after) => after as u8,
            Within::Description => 3,
            Within::Config(quoted) => 4 + u8::from(quoted),
            Within::Quote(close) => 6 + 2 * close as u8,
            Within::Markdown(close) => 7 + 2 * close as u8,
        };
        Self([open.depth, within << 1 | u8::from(open.directive)])
    }
}
impl From<Flow> for Open {
    fn from(Flow([depth, within]): Flow) -> Self {
        const AFTER: [After; 3] = [After::Nothing, After::Node, After::Link];
        let directive = within & 1 == 1;
        let within = match usize::from(within >> 1) {
            n @ 0..3 => Within::Statements(AFTER[n]),
            3 => Within::Description,
            n @ 4..6 => Within::Config(n == 5),
            n if n % 2 == 0 => Within::Quote(CLOSERS[n / 2 - 3]),
            n => Within::Markdown(CLOSERS[n / 2 - 3]),
        };
        Self {
            depth,
            within,
            directive,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Within {
    Statements(After),
    /// The text of `accDescr {`, until a `}`.
    Description,
    /// The text of `@{` after a node, until a `}`, and whether a quote is open in it.
    Config(bool),
    /// A quoted label, and what closes it after the quote.
    Quote(Closer),
    /// The same, for a label that starts with a backtick.
    Markdown(Closer),
}
/// What the last statement ended with. Mermaid lets it go on over line endings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum After {
    Nothing,
    /// A link can follow.
    Node,
    /// A node has to follow.
    Link,
}
/// What closes a label.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Closer {
    /// `]`
    Square,
    /// `)`
    Round,
    /// `}`
    Diamond,
    /// `])`
    Stadium,
    /// `]]`
    Subroutine,
    /// `)]`
    Cylinder,
    /// `))`
    Circle,
    /// `)))`
    DoubleCircle,
    /// `}}`
    Hexagon,
    /// `-)`
    Ellipse,
    /// `/]` or `\]`
    Slant,
    /// `|`, after the text of a link.
    Pipe,
    /// The rest of an arrow that started with `--`.
    Thin,
    /// The rest of one that started with `==`.
    Thick,
    /// The rest of one that started with `-.`.
    Dotted,
    /// Only the quote, after a subgraph's name.
    Quote,
    /// `]`, after a subgraph's title.
    Title,
}
use Closer::*;
/// In the order of their numbers.
const CLOSERS: [Closer; 17] = [
    Square,
    Round,
    Diamond,
    Stadium,
    Subroutine,
    Cylinder,
    Circle,
    DoubleCircle,
    Hexagon,
    Ellipse,
    Slant,
    Pipe,
    Thin,
    Thick,
    Dotted,
    Quote,
    Title,
];
impl Closer {
    fn arrow(self) -> bool {
        matches!(self, Thin | Thick | Dotted)
    }
    /// The length of this mark where it is next.
    fn width(self, s: &[u16]) -> usize {
        // Mermaid takes the longest mark, so `]]` doesn't close a `[`.
        match (self, s) {
            (Stadium, [93, 41, ..])
            | (Subroutine, [93, 93, ..])
            | (Cylinder, [41, 93, ..])
            | (Hexagon, [125, 125, ..])
            | (Ellipse, [45, 41, ..])
            | (Slant, [47 | 92, 93, ..]) => 2,
            (DoubleCircle, [41, 41, 41, ..]) => 3,
            (Square | Title, [93, 41 | 93, ..])
            | (Round | Circle, [41, 41, 41, ..] | [41, 93, ..])
            | (Circle, [41, 41, 93, ..]) => 0,
            (Circle, [41, 41, ..]) => 2,
            (Square | Title, [93, ..])
            | (Round, [41, ..])
            | (Diamond, [125, ..])
            | (Pipe, [124, ..]) => 1,
            // Only where such an arrow can start: a long line of text can have many
            // of the others' units.
            (Thin, [45, 45, ..] | [60 | 111 | 120, 45, 45, ..])
            | (Thick, [61, 61, ..] | [60 | 111 | 120, 61, 61, ..])
            | (Dotted, [46, ..] | [45 | 60 | 111 | 120, 46, ..] | [60 | 111 | 120, 45, 46, ..]) => {
                match arrow(s) {
                    Some((width, _, false)) => width,
                    _ => 0,
                }
            }
            _ => 0,
        }
    }
    /// How much text comes before this mark, or before one that can't be in it.
    fn text(self, s: &[u16]) -> usize {
        let stops = |i: usize| {
            let s = &s[i..];
            match (self, s) {
                (Thin, [45, 45, ..]) | (Thick, [61, ..]) | (Dotted, [46, ..]) => true,
                (Thin | Thick | Dotted, [34, ..]) => true,
                (Thin | Thick | Dotted, _) => self.width(s) > 0,
                (Slant, [47 | 92, 93, ..]) => true,
                (Slant, [c, ..]) => matches!(c, 40 | 41 | 91 | 93 | 123 | 125),
                (Ellipse, [45, 41, ..]) => true,
                (Ellipse, [124, ..]) => false,
                (_, [c, ..]) => matches!(c, 34 | 40 | 41 | 91 | 93 | 123..=125),
                _ => false,
            }
        };
        let (mut i, mut tags) = (0, Tags::NEW);
        while i < s.len() && !stops(i) {
            i += tags.step(s, i)
        }
        i
    }
}
/// The marks that open a shape, and what closes it. One comes before those it starts with.
const SHAPES: [(&[u8], Closer); 13] = [
    (b"(((", DoubleCircle),
    (b"((", Circle),
    (b"([", Stadium),
    (b"(-", Ellipse),
    (b"(", Round),
    (b"[[", Subroutine),
    (b"[(", Cylinder),
    (b"[/", Slant),
    (b"[\\", Slant),
    (b"[", Square),
    (b"{{", Hexagon),
    (b"{", Diamond),
    (b">", Square),
];

fn count(s: &[u16], unit: u8) -> usize {
    s.iter().take_while(|&&c| c == u16::from(unit)).count()
}
/// The length of an arrow, its kind, and whether it only starts one that has text.
fn arrow(s: &[u16]) -> Option<(usize, Closer, bool)> {
    let start = usize::from(matches!(s, [60 | 111 | 120, ..]));
    let rest = &s[start..];
    let head = |n: usize| usize::from(matches!(rest.get(n), Some(62 | 111 | 120)));
    let line = |unit, kind| match count(rest, unit) {
        0 | 1 => None,
        n if n + head(n) > 2 => Some((start + n + head(n), kind, false)),
        n => Some((start + n, kind, true)),
    };
    match rest {
        [61, ..] => line(b'=', Thick),
        [45, 45, ..] => line(b'-', Thin),
        [45, 46, ..] | [46, ..] => {
            let dash = count(rest, b'-');
            let dots = dash + count(&rest[dash..], b'.');
            if rest.get(dots) == Some(&45) {
                Some((start + dots + 1 + head(dots + 1), Dotted, false))
            } else {
                (dash > 0).then_some((start + 2, Dotted, true))
            }
        }
        [126, 126, 126, ..] if start == 0 => Some((count(s, b'~'), Thin, false)),
        _ => None,
    }
}
/// The keyword that is next, and its length.
fn word(s: &[u16]) -> Option<(Word, usize)> {
    let first = *s.first()?;
    let next = |&&(w, _): &&(&[u8], Word)| {
        u16::from(w[0]) == first
            && after(s, w).is_some_and(|rest| match w {
                b"click" | b"href" | b"call" => rest.first().is_none_or(|&c| space(c)),
                _ => boundary(rest, 0),
            })
    };
    let &(w, word) = WORDS.iter().find(next)?;
    Some((word, w.len()))
}
/// The keyword that starts a statement, and its length.
fn statement(s: &[u16]) -> Option<(Word, usize)> {
    if let Some(rest) = after(s, b"direction") {
        let value = &rest[spaces(rest)..];
        let directed = DIRECTIONS[..5].iter().any(|d| after(value, d).is_some());
        return (directed && value.len() < rest.len()).then_some((Word::Direction, 9));
    }
    let title = after(s, b"accTitle");
    if let Some(rest) = title.or_else(|| after(s, b"accDescr")) {
        let mark = rest.iter().find(|&&c| !space(c));
        let described = mark == Some(&58) || mark == Some(&123) && title.is_none();
        return described.then_some((Word::Accessible, 8));
    }
    word(s).filter(|&(word, _)| !matches!(word, Word::Graph | Word::Other))
}
/// The length of an ID. Mermaid looks for a keyword or an arrow at the start of
/// each of its tokens, and joins what is left.
fn id(s: &[u16]) -> usize {
    let mut n = 0;
    while let Some(&c) = s.get(n) {
        let rest = &s[n..];
        if arrow(rest).is_some() || word(rest).is_some() {
            break;
        }
        n += match c {
            34 => break,
            48..=57 => rest.iter().take_while(|c| matches!(c, 48..=57)).count(),
            35 | 38 | 42 | 44 => 1,
            58 if count(rest, b':') < 3 => 1,
            128.. if !space(c) => 1,
            _ => match (0..rest.len()).find(|&i| !in_id(&rest[i..])) {
                Some(0) if c == 45 => 1,
                Some(0) => break,
                width => width.unwrap_or(rest.len()),
            },
        }
    }
    n
}
/// The length of a subgraph's name, with the space after it. It is like an ID, but
/// can have spaces and some keywords, and no comma.
fn name(s: &[u16]) -> usize {
    let mut n = 0;
    while let Some(&c) = s.get(n) {
        let rest = &s[n..];
        n += match word(rest) {
            // Mermaid's `end` takes the line ending after it, so no line can end with one.
            Some((Word::End, width)) if width + spaces(&rest[width..]) == rest.len() => break,
            Some((Word::Click | Word::Other, _)) => break,
            Some((_, width)) => width,
            None if space(c) => spaces(rest),
            None if after(rest, b"default").is_some_and(|rest| boundary(rest, 0)) => break,
            None => {
                let width = id(rest);
                match rest[..width].iter().position(|&c| c == 44) {
                    Some(comma) => return n + comma,
                    None if width == 0 => break,
                    None => width,
                }
            }
        }
    }
    n
}
fn in_id(s: &[u16]) -> bool {
    match s {
        // A directive.
        [37, 37, 123, ..] => false,
        [45, next, ..] => !matches!(next, 45 | 46 | 62),
        [
            33..=39 | 42 | 43 | 45..=57 | 63 | 65..=90 | 92 | 95..=122,
            ..,
        ] => true,
        _ => false,
    }
}
/// Finds the attributes of tags. Mermaid rewrites the quotes around their values,
/// so they neither open nor close a label.
struct Tags {
    /// Where the last tag ends, or nothing once no tag does.
    end: Option<usize>,
}
impl Tags {
    const NEW: Self = Self { end: Some(0) };
    /// How much of the text at `i` goes together: a value with its quotes, or one unit.
    fn step(&mut self, s: &[u16], i: usize) -> usize {
        let Some(end) = self.end else { return 1 };
        if i < end {
            if let [61, 34, value @ ..] = &s[i..end]
                && let Some(n) = value.iter().position(|&c| c == 34)
            {
                return n + 3;
            }
        } else if s[i] == 60 && !boundary(s, i + 1) {
            self.end = s[i..].iter().position(|&c| c == 62).map(|n| i + n)
        }
        1
    }
}
/// How a quoted text starts: the length before the text, and whether it is Markdown.
fn opened(s: &[u16]) -> Option<(usize, bool)> {
    match s {
        [34, 96, ..] => Some((2, true)),
        [34, ..] => Some((1, false)),
        _ => None,
    }
}
/// The length of a quoted text up to its last quote, if it ends here.
fn quote(s: &[u16], markdown: bool) -> Option<usize> {
    if markdown {
        return s.windows(2).position(|w| w == [96, 34]).map(|n| n + 2);
    }
    let (mut i, mut tags) = (0, Tags::NEW);
    while *s.get(i)? != 34 {
        i += tags.step(s, i)
    }
    Some(i + 1)
}

impl Flow {
    pub(crate) fn depth(self) -> usize {
        self.0[0].into()
    }
    /// The state after a line that a directive continues from.
    pub(crate) fn in_directive(self) -> Self {
        Open {
            directive: true,
            ..self.into()
        }
        .into()
    }
    /// What is missing if the diagram ends here.
    pub(crate) fn end(self) -> Option<MermaidToken> {
        match Open::from(self).within {
            Within::Statements(After::Link) => Some(MissingId),
            Within::Quote(_) | Within::Markdown(_) | Within::Config(_) => Some(MissingClose),
            _ => (self.depth() > 0).then_some(MissingClose),
        }
    }
}

/// Reads a line without its ending.
// `emit` is `dyn` for the reason that `gantt::line` gives.
pub(crate) fn line(
    line: &[u16],
    state: Flow,
    emit: &mut dyn FnMut(MermaidToken, usize),
) -> LexerState {
    let state = Open::from(state);
    let mut r = Reader::new(line, state, emit);
    if state.directive {
        let mut parts = line.windows(DIRECTIVE_END.len());
        r.state.directive = !parts.any(|w| w == DIRECTIVE_END);
        r.take(Comment, line.len());
        return LexerState::Flow(r.state.into());
    }
    let directive = open_directive(line).map(|(at, _)| at);
    // Mermaid removes a line that is a comment, also inside a label.
    if directive.is_none() && line[spaces(line)..].starts_with(&[37, 37]) {
        r.space();
        r.take(Comment, r.s.len());
        return LexerState::Flow(r.state.into());
    }
    r.s = &line[..directive.unwrap_or(line.len())];
    match state.within {
        Within::Description => r.description(),
        Within::Config(quoted) => {
            r.config(quoted);
            r.nodes(true)
        }
        Within::Quote(close) | Within::Markdown(close) => {
            let closed = r.quoted(close, matches!(state.within, Within::Markdown(_)), 0);
            match close {
                Quote => r.title(),
                Title => {}
                Pipe | Thin | Thick | Dotted => {
                    if r.target(close, closed) {
                        r.nodes(false)
                    }
                }
                _ => {
                    r.details();
                    r.nodes(true)
                }
            }
        }
        _ => {}
    }
    // Mermaid lets a statement follow a description without a `;`.
    if !matches!(state.within, Within::Statements(_) | Within::Description) {
        r.rest()
    }
    let state = r.statements();
    if let Some(at) = directive {
        (r.emit)(Comment, line.len() - at)
    }
    match state {
        LexerState::Flow(flow) if directive.is_some() => LexerState::Flow(flow.in_directive()),
        state => state,
    }
}
/// The length of a flowchart's keyword at the start of its header.
pub(crate) fn keyword(s: &[u16]) -> Option<usize> {
    let is = |word: &&&[u8]| after(s, word).is_some_and(|rest| boundary(rest, 0));
    let width = HEADERS.iter().find(is)?.len();
    // Mermaid knows no other name that goes on, such as `flowchart-v2`.
    (s.get(width) != Some(&45)).then_some(width)
}
/// Reads what follows the keyword on its line.
pub(crate) fn header(line: &[u16], emit: &mut dyn FnMut(MermaidToken, usize)) -> LexerState {
    let state = Open {
        depth: 0,
        within: Within::Statements(After::Nothing),
        directive: false,
    };
    let mut r = Reader::new(line, state, emit);
    r.space();
    r.direction();
    r.rest();
    r.statements()
}

impl Reader<'_, '_, Open> {
    /// Reads statements up to the end of the line.
    fn statements(&mut self) -> LexerState {
        while !self.s.is_empty() {
            if !self.next() {
                return LexerState::Text;
            }
        }
        LexerState::Flow(self.state.into())
    }
    /// Reads a statement or a separator. Returns whether its subgraph fits.
    fn next(&mut self) -> bool {
        self.gap();
        if self.s.is_empty() {
            return true;
        }
        let was = self.state.within;
        self.state.within = Within::Statements(After::Nothing);
        let word = statement(self.s);
        let separator = self.s.first() == Some(&59);
        if was == Within::Statements(After::Link) && (word.is_some() || separator) {
            self.missing(MissingId)
        }
        if separator {
            self.take(Separator, 1);
            return true;
        }
        match word {
            Some((Word::Subgraph, width)) => {
                let Some(depth) = self.state.depth.checked_add(1) else {
                    self.take(Literal, self.s.len());
                    return false;
                };
                self.state.depth = depth;
                self.take(Block, width);
                self.subgraph()
            }
            Some((Word::End, width)) => {
                // Mermaid lets a statement follow without a `;`.
                match self.state.depth.checked_sub(1) {
                    Some(depth) => {
                        self.state.depth = depth;
                        self.take(BlockEnd, width)
                    }
                    None => self.take(Unexpected, width),
                }
                return true;
            }
            Some((Word::Direction, width)) => {
                self.take(Keyword, width);
                self.space();
                self.take(Value, 2);
                // Mermaid ignores what follows, also after a `;`.
                self.take(Literal, self.s.len())
            }
            Some((Word::Accessible, width)) => {
                if self.s[width..].iter().find(|&&c| !space(c)) == Some(&123) {
                    self.description()
                } else {
                    self.take(Literal, self.s.len())
                }
                return true;
            }
            Some((word, width)) => {
                self.take(Keyword, width);
                self.gap();
                self.styled(word)
            }
            None => {
                let after = was == Within::Statements(After::Node);
                let follows = after && arrow(self.s).is_some();
                if !follows || self.linked() {
                    self.nodes(false)
                }
            }
        }
        self.rest();
        true
    }
    /// Skips space. A directive after it takes the rest of the line, so that the line
    /// ends there for what reads on.
    fn gap(&mut self) {
        self.space();
        if self.s.starts_with(DIRECTIVE) {
            self.take(Comment, self.s.len())
        }
    }
    fn done(&self) -> bool {
        self.s.first().is_none_or(|&c| c == 59)
    }
    /// Whether what was read goes on in the next line.
    fn open(&self) -> bool {
        !matches!(self.state.within, Within::Statements(_))
    }
    /// What Mermaid doesn't expect before the statement ends.
    fn rest(&mut self) {
        self.gap();
        if !self.done() {
            let end = self.s.iter().position(|&c| c == 59);
            self.text(Unexpected, end.unwrap_or(self.s.len()))
        }
    }

    fn direction(&mut self) {
        let named = DIRECTIONS
            .iter()
            .any(|d| after(self.s, d).is_some_and(|rest| boundary(rest, 0)));
        let width = match self.s {
            _ if named => 2,
            [60 | 62 | 94, ..] => 1,
            [118, rest @ ..] if boundary(rest, 0) => 1,
            _ => 0,
        };
        self.take(Value, width)
    }
    fn description(&mut self) {
        let end = self.s.iter().position(|&c| c == 125);
        self.state.within = match end {
            Some(_) => Within::Statements(After::Nothing),
            None => Within::Description,
        };
        self.take(Literal, end.map_or(self.s.len(), |at| at + 1))
    }
    /// Reads a subgraph's name and title.
    fn subgraph(&mut self) {
        // It needs no name, but Mermaid expects one after a space.
        if self.done() {
            return;
        }
        self.gap();
        let quoted = opened(self.s).map(|(prefix, markdown)| {
            let end = quote(&self.s[prefix..], markdown)?;
            (end > 1).then_some(prefix + end)
        });
        let width = match quoted {
            // It goes on in the next line, or is empty.
            Some(None) => {
                self.label(Quote);
                return self.title();
            }
            Some(Some(end)) => end + spaces(&self.s[end..]),
            None => name(self.s),
        };
        let titled = self.s.get(width) == Some(&91);
        // Without a title, Mermaid makes one of a name with spaces, and no ID.
        let spaced = !titled && self.s[..width].iter().any(|&c| space(c));
        self.text(if spaced { Label } else { Id }, width);
        if width == 0 && (titled || self.done()) {
            self.missing(MissingId)
        }
        self.title()
    }
    /// Reads a subgraph's title, if it has one after its name.
    fn title(&mut self) {
        // Mermaid reads `[/` as the start of another shape.
        if let [91, rest @ ..] = self.s
            && !matches!(rest, [47 | 92, ..])
        {
            self.take(MermaidToken::Open, 1);
            self.label(Title);
        }
    }
    /// What follows `class`, `classDef`, `style`, `linkStyle` or `click`.
    fn styled(&mut self, word: Word) {
        let first = self.s.iter().position(|&c| c == 59 || space(c));
        let first = first.unwrap_or(self.s.len());
        let named = match word {
            Word::Class => self.names(Reference, MissingTarget, id(self.s)),
            Word::ClassDef => self.names(Value, MissingValue, id(self.s)),
            Word::Style => self.name(Reference, MissingTarget, id(self.s)),
            Word::Click => self.names(Reference, MissingTarget, first),
            _ => self.name(Value, MissingValue, first),
        };
        if !named {
            return;
        }
        let mut quoted = false;
        let width = match word {
            Word::Class => id(self.s),
            // A `;` can be in a quoted address.
            _ => {
                let end = self.s.iter().position(|&c| {
                    quoted ^= c == 34;
                    c == 59 && !quoted
                });
                end.unwrap_or(self.s.len())
            }
        };
        self.name(Value, MissingValue, width);
    }
    /// Text of a width, if there is any. Returns whether there is.
    fn name(&mut self, kind: MermaidToken, missing: MermaidToken, width: usize) -> bool {
        if width == 0 && self.done() {
            self.missing(missing)
        }
        self.text(kind, width);
        self.gap();
        width > 0
    }
    /// The names in text of a width, which Mermaid splits at its commas.
    fn names(&mut self, kind: MermaidToken, missing: MermaidToken, mut left: usize) -> bool {
        if left == 0 {
            return self.name(kind, missing, 0);
        }
        while left > 0 {
            let width = self.s[..left].iter().position(|&c| c == 44);
            let width = width.unwrap_or(left);
            self.take(kind, width);
            left -= width;
            if left > 0 {
                self.take(Comma, 1);
                left -= 1
            }
        }
        self.gap();
        true
    }

    /// Reads nodes and the links between them, from a node, or from what follows one.
    fn nodes(&mut self, mut read: bool) {
        loop {
            if !read {
                self.node()
            }
            read = false;
            if self.open() || !self.more() {
                return;
            }
        }
    }
    fn node(&mut self) {
        let width = id(self.s);
        if width == 0 {
            // What can't be a node is unexpected instead.
            if self.done() || arrow(self.s).is_some() {
                self.missing(MissingId)
            }
            return;
        }
        self.take(Node, width);
        if self.s.starts_with(&[91, 124]) {
            // One property comes before the label, as in `[|a:b|c]`.
            self.take(MermaidToken::Open, 2);
            let width = Pipe.text(self.s);
            self.take(Literal, width);
            if self.s.first() == Some(&124) {
                self.take(Mark, 1);
                self.label(Square);
            } else {
                self.missing(MissingClose)
            }
        } else if let Some((mark, close)) = SHAPES.iter().find(|(m, _)| after(self.s, m).is_some())
        {
            self.take(MermaidToken::Open, mark.len());
            self.label(*close);
        }
        self.details()
    }
    /// A node's class and settings.
    fn details(&mut self) {
        if self.s.starts_with(&[58; 3]) {
            self.take(Keyword, 3);
            let width = id(self.s);
            self.take(Value, width);
            if width == 0 {
                self.missing(MissingValue)
            }
        }
        if self.s[spaces(self.s)..].starts_with(&[64, 123]) {
            self.space();
            self.config(false)
        }
    }
    /// The text of a node's settings, up to a `}` outside quotes.
    fn config(&mut self, mut quoted: bool) {
        let end = self.s.iter().position(|&c| {
            quoted ^= c == 34;
            c == 125 && !quoted
        });
        self.state.within = match end {
            Some(_) => Within::Statements(After::Nothing),
            None => Within::Config(quoted),
        };
        self.take(Literal, end.map_or(self.s.len(), |at| at + 1))
    }
    /// Reads what comes between two nodes. Returns whether a node is next.
    fn more(&mut self) -> bool {
        self.state.within = Within::Statements(After::Node);
        let left = self.s.len();
        self.gap();
        // Without space around it, a `&` is part of an ID.
        if self.s.len() < left
            && let [38, rest @ ..] = self.s
            && rest.first().is_none_or(|&c| space(c))
        {
            self.take(Mark, 1);
            self.gap();
            return true;
        }
        self.linked()
    }
    /// Reads a link, if one is next. Returns whether a node follows on this line.
    fn linked(&mut self) -> bool {
        // A link's ID ends with a `@`.
        let at = id(self.s);
        if at > 0
            && let [64, rest @ ..] = &self.s[at..]
        {
            let rest = &rest[spaces(rest)..];
            if rest.is_empty() || arrow(rest).is_some() {
                self.take(Id, at);
                self.take(Mark, 1);
                self.space();
                if rest.is_empty() {
                    self.missing(MissingArrow)
                }
            }
        }
        let Some((width, kind, starts)) = arrow(self.s) else {
            return false;
        };
        self.state.within = Within::Statements(After::Nothing);
        self.take(Arrow, width);
        self.space();
        if starts {
            let closed = self.label(kind);
            self.target(kind, closed)
        } else if self.s.first() == Some(&124) {
            self.take(MermaidToken::Open, 1);
            let closed = self.label(Pipe);
            self.target(Pipe, closed)
        } else {
            self.target(kind, true)
        }
    }
    /// Reads up to the node that a link leads to, which can be on a later line.
    fn target(&mut self, close: Closer, closed: bool) -> bool {
        self.gap();
        if !closed || self.open() {
            return false;
        }
        if self.s.is_empty() && close != Pipe {
            self.state.within = Within::Statements(After::Link);
            return false;
        }
        true
    }

    /// Reads a label and the mark that closes it. Returns whether it is closed.
    fn label(&mut self, close: Closer) -> bool {
        if let Some((prefix, markdown)) = opened(self.s) {
            return self.quoted(close, markdown, prefix);
        }
        let width = close.text(self.s);
        if width == 0 && close.width(self.s) > 0 {
            self.missing(MissingLabel)
        }
        let lead = spaces(self.s).min(width);
        self.take(Space, lead);
        self.text(Label, width - lead);
        self.close(close)
    }
    /// Reads a quoted label from after its first `prefix` units.
    fn quoted(&mut self, close: Closer, markdown: bool, prefix: usize) -> bool {
        // The lines of a label after its first are kept as they are.
        let kind = if prefix == 0 { Literal } else { Label };
        let Some(end) = quote(&self.s[prefix..], markdown) else {
            self.state.within = if markdown {
                Within::Markdown(close)
            } else {
                Within::Quote(close)
            };
            self.take(kind, self.s.len());
            return false;
        };
        self.state.within = Within::Statements(After::Nothing);
        let empty = prefix > 0 && end == prefix;
        let mut width = prefix + end;
        // Mermaid adds text that follows the quote to the label, and skips two
        // quotes. So `a["say "x""]` has a label.
        if close != Quote {
            width += close.text(&self.s[width..]);
            while self.s[width..].starts_with(&[34, 34]) {
                width += 2;
                width += close.text(&self.s[width..])
            }
        }
        if close.arrow() {
            width = trimmed(&self.s[..width])
        }
        let empty = empty && width == prefix + end;
        self.text(if empty { Literal } else { kind }, width);
        if empty {
            self.missing(MissingLabel)
        }
        close == Quote || self.close(close)
    }
    fn close(&mut self, close: Closer) -> bool {
        let kind = if close.arrow() { Arrow } else { Close };
        if close.width(self.s) == 0 {
            if self.s.is_empty() {
                self.missing(if close.arrow() {
                    MissingArrow
                } else {
                    MissingClose
                });
                return false;
            }
            // In `a[x) --> b[y]` the `)` closes the label. In `a[f(x)]` the last `]` does.
            let marks = |c: &&u16| matches!(c, 41 | 93 | 125);
            let wrong = self.s.iter().take_while(marks).count();
            let within = if wrong > 0 { wrong } else { self.s.len() };
            let mut at = 0;
            while at < within && close.width(&self.s[at..]) == 0 {
                // An arrow can't start later in the same dots either.
                at += count(&self.s[at..], b'.').max(1)
            }
            self.text(Unexpected, at.min(within));
            if at >= within {
                return wrong > 0;
            }
        }
        self.take(kind, close.width(self.s));
        true
    }
}
