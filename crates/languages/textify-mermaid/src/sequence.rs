//! Sequence diagrams, read as Mermaid 11.17.2's lexer reads them. Its keywords
//! ignore case and win over a participant's name. A `;` ends a statement, and a
//! `#` starts a comment, unless they are part of an entity such as `#58;`.
use super::{
    DIRECTIVE_END, LexerState, MermaidSyntax, MermaidToken, MermaidToken::*, boundary,
    open_directive, space, spaces, starts, trimmed, word_len,
};
use textify_syntax::{Place, Syntax};

pub(crate) const SEQUENCE: &[u8] = b"sequenceDiagram";
/// The words that Mermaid doesn't read as a participant.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Word {
    /// Opens a block that can have this kind of part, if any.
    Block(u16),
    /// Starts a part of a block.
    Part(u16),
    End,
    Participant,
    Create,
    /// Takes one participant.
    One,
    Note,
    Over,
    Beside,
    Autonumber,
    /// Only with a value, or with nothing after it yet.
    Title,
    /// `accTitle` or `accDescr`, only when a `:` or a `{` follows.
    Accessible,
    /// Its statement is kept as text.
    Kept,
    Other,
}
const WORDS: [(&[u8], Word); 33] = [
    (b"loop", Word::Block(0)),
    (b"rect", Word::Block(0)),
    (b"opt", Word::Block(0)),
    (b"break", Word::Block(0)),
    (b"box", Word::Block(0)),
    (b"alt", Word::Block(1)),
    (b"else", Word::Part(1)),
    (b"par", Word::Block(2)),
    (b"par_over", Word::Block(2)),
    (b"and", Word::Part(2)),
    (b"critical", Word::Block(3)),
    (b"option", Word::Part(3)),
    (b"end", Word::End),
    (b"participant", Word::Participant),
    (b"actor", Word::Participant),
    (b"create", Word::Create),
    (b"destroy", Word::One),
    (b"activate", Word::One),
    (b"deactivate", Word::One),
    (b"note", Word::Note),
    (b"over", Word::Over),
    (b"left of", Word::Beside),
    (b"right of", Word::Beside),
    (b"autonumber", Word::Autonumber),
    (b"title", Word::Title),
    (b"accTitle", Word::Accessible),
    (b"accDescr", Word::Accessible),
    (b"links", Word::Kept),
    (b"link", Word::Kept),
    (b"properties", Word::Kept),
    (b"details", Word::Kept),
    (b"off", Word::Other),
    (SEQUENCE, Word::Other),
];
/// An arrow comes before the ones it starts with.
const ARROWS: [&[u8]; 26] = [
    b"<<-->>", b"<<->>", b"-->>", b"->>", b"-->", b"->", b"--x", b"-x", b"--)", b"-)", b"--|\\",
    b"--|/", b"--\\\\", b"--//", b"/|--", b"\\|--", b"//--", b"\\\\--", b"-|\\", b"-|/", b"-\\\\",
    b"-//", b"/|-", b"\\|-", b"//-", b"\\\\-",
];
/// What ends a participant's name, besides the units that `NAME` excludes.
const STOPS: [&[u8]; 12] = [
    b"--", b"-x", b"-)", b"-\\", b"-/", b"-|\\", b"-|/", b"/|-", b"\\|-", b"//-", b"\\\\-", b"()",
];
const NAME: &[u8] = b"+<->:,;";
const NAME_START: &[u8] = b"+<->:,;/\\()";
const ID: &[u8] = b"<>:,;@";

/// What a line of a sequence diagram starts in. Each line of a note keeps two of
/// these inside its own state, where only two bytes are free.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Sequence([u8; 2]);
impl Sequence {
    fn new(blocks: Blocks, within: Within) -> Self {
        Self((blocks.0 << 2 | within as u16).to_ne_bytes())
    }
    fn blocks(self) -> Blocks {
        Blocks(u16::from_ne_bytes(self.0) >> 2)
    }
    fn within(self) -> Within {
        match u16::from_ne_bytes(self.0) & 3 {
            0 => Within::Statements,
            1 => Within::Directive,
            2 => Within::Description,
            _ => Within::Config,
        }
    }
    /// The state after a line that a directive continues from.
    pub(crate) fn in_directive(self) -> Self {
        Self::new(self.blocks(), Within::Directive)
    }
    /// Whether the diagram can't end here.
    pub(crate) fn unclosed(self) -> bool {
        self.blocks().depth() > 0 || self.within() == Within::Config
    }
}
impl Default for Sequence {
    fn default() -> Self {
        Self::new(Blocks(1), Within::Statements)
    }
}
#[derive(Clone, Copy, Eq, PartialEq)]
enum Within {
    Statements,
    /// A directive, until its `}%%`.
    Directive,
    /// The text of `accDescr {`, until a `}`.
    Description,
    /// The text of `@{` after a participant's name, until a `}`.
    Config,
}
/// The blocks that are open, from the outermost in. After a 1, each takes two
/// bits, for the parts it can have.
#[derive(Clone, Copy)]
struct Blocks(u16);
impl Blocks {
    /// As many as fit beside [`Within`].
    const MOST: usize = 6;
    fn depth(self) -> usize {
        self.0.ilog2() as usize / 2
    }
    fn open(self, parts: u16) -> Option<Self> {
        (self.depth() < Self::MOST).then_some(Self(self.0 << 2 | parts))
    }
    fn close(self) -> Self {
        Self(self.0 >> 2)
    }
    /// Which parts the innermost block can have.
    fn parts(self) -> u16 {
        match self.depth() {
            0 => 0,
            _ => self.0 & 3,
        }
    }
}

/// How far down a line goes among the branches that are open before it: two for
/// each block that it closes, and one more to start a part of the block it is then
/// in. A line that starts with such a part is a `Section`, and that one isn't counted.
pub(crate) fn level(kinds: impl Iterator<Item = MermaidToken>) -> usize {
    let (mut down, mut opened) = (0, 0);
    for kind in kinds {
        match kind {
            Block => opened += 1,
            BlockEnd if opened > 0 => opened -= 1,
            BlockEnd => down = down / 2 * 2 + 2,
            Section if opened == 0 => down = down / 2 * 2 + 1,
            _ => {}
        }
    }
    down
}
/// Where a line goes in the tree. A block's branch is at twice the depth it opens
/// in, and those of its parts are one deeper. After a line that ends a branch, none
/// can stay.
// Inlined where the tree is built, it adds 3 KB to every Wasm module with Mermaid.
#[inline(never)]
pub(crate) fn place(s: &Syntax<MermaidSyntax>, before: Sequence, after: &LexerState) -> Place {
    let part = s.level == 0 && s.kind == MermaidSyntax::Section;
    let down = s.level + usize::from(part);
    let at = 2 * before.blocks().depth() - down;
    let opens = match after {
        LexerState::Sequence(after) => 2 * after.blocks().depth() > at,
        // More blocks than fit.
        _ => true,
    };
    if opens {
        Place::Opens(at)
    } else {
        // A line that closes a block is still in it.
        Place::Ends(at + usize::from(down > 0))
    }
}

/// The length of an entity, such as `#58;` or `#quot;`.
fn entity(s: &[u16]) -> usize {
    if s.first() != Some(&35) {
        return 0;
    }
    match word_len(&s[1..]) {
        n if n > 0 && s.get(n + 1) == Some(&59) => n + 2,
        _ => 0,
    }
}
/// How much comes before one of these units, outside an entity.
fn until(s: &[u16], ends: &[u8]) -> usize {
    let mut i = 0;
    while i < s.len() {
        match entity(&s[i..]) {
            0 if s[i] < 128 && ends.contains(&(s[i] as u8)) => break,
            n => i += n.max(1),
        }
    }
    i
}
/// The rest of a statement.
fn statement(s: &[u16]) -> usize {
    until(s, b"#;")
}
/// Where Mermaid's lexer starts a token, these skip the rest of the line.
fn comment(s: &[u16]) -> bool {
    match s {
        [37, c, ..] => *c != 123,
        [35, ..] => entity(s) == 0,
        [c, 37, 37, ..] => *c != 125,
        _ => matches!(s, [37]),
    }
}
/// The length of a participant's name where one is used, with the space after it.
fn name(s: &[u16]) -> usize {
    let mut n = until(s, NAME_START);
    while n > 0 && !STOPS.iter().any(|stop| starts(&s[n..], stop)) {
        let dashes = s[n..].iter().take_while(|&&c| c == 45).count();
        match until(&s[n + dashes..], NAME) {
            0 => break,
            more => n += dashes + more,
        }
    }
    n
}
/// Whether an `as` and a label are next.
fn alias(s: &[u16]) -> bool {
    starts(s, b"as") && s.get(2).is_none_or(|&c| space(c))
}
/// A number that Mermaid reads as one, which space or the line's end follows.
fn number(s: &[u16]) -> usize {
    let digits = |s: &[u16]| s.iter().take_while(|c| matches!(c, 48..=57)).count();
    let whole = digits(s);
    let part = match s.get(whole) {
        Some(46) => digits(&s[whole + 1..]),
        _ => 0,
    };
    let n = match part {
        0 => whole,
        1 | 2 => whole + 1 + part,
        _ => return 0,
    };
    if n > 0 && s.get(n).is_none_or(|&c| c == 32) {
        n
    } else {
        0
    }
}

/// Reads a line without its ending.
// `emit` is `dyn` for the reason that `gantt::line` gives.
pub(crate) fn line(
    line: &[u16],
    state: Sequence,
    emit: &mut dyn FnMut(MermaidToken, usize),
) -> LexerState {
    let within = state.within();
    let mut r = Reader::new(line, state, emit);
    match within {
        Within::Directive => {
            let mut parts = line.windows(DIRECTIVE_END.len());
            if parts.any(|w| w == DIRECTIVE_END) {
                r.within = Within::Statements
            }
            r.take(Comment, line.len())
        }
        // Mermaid removes a line that is a comment before it reads the rest.
        Within::Description | Within::Config if line[spaces(line)..].starts_with(&[37, 37]) => {
            r.take(Literal, line.len())
        }
        Within::Description | Within::Config => {
            r.braces(within);
            r.statements()
        }
        Within::Statements => {
            let directive = open_directive(line).map(|(at, _)| at);
            r.s = &line[..directive.unwrap_or(line.len())];
            r.statements();
            if let Some(at) = directive {
                r.s = &line[at..];
                r.within = Within::Directive;
                r.take(Comment, r.s.len())
            }
        }
    }
    r.state()
}
/// Reads what follows a `sequenceDiagram` header on its line.
pub(crate) fn header(line: &[u16], emit: &mut dyn FnMut(MermaidToken, usize)) -> LexerState {
    let mut r = Reader::new(line, Default::default(), emit);
    r.statements();
    r.state()
}

struct Reader<'a, 'e> {
    s: &'a [u16],
    blocks: Blocks,
    /// After a block that doesn't fit. Nothing is known about what follows.
    full: bool,
    within: Within,
    emit: &'e mut dyn FnMut(MermaidToken, usize),
}
// Inlined, the first four functions add 6 KB to every Wasm module with Mermaid.
impl<'a, 'e> Reader<'a, 'e> {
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
    fn at(&self, word: &[u8]) -> bool {
        starts(self.s, word) && boundary(self.s, word.len())
    }
    #[inline(never)]
    fn word(&self) -> Option<(Word, usize)> {
        // Comparing whole words first made opening a diagram 40% slower.
        let first = self.s.first().map_or(0, |&c| c | 32);
        let mut words = WORDS.iter();
        let &(w, word) = words.find(|(w, _)| u16::from(w[0]) == first && self.at(w))?;
        let read = match word {
            Word::Title => {
                let (value, _) = self.value();
                spaces(value) == value.len() || self.valued()
            }
            Word::Accessible => self.described().is_some(),
            _ => true,
        };
        read.then_some((word, w.len()))
    }
    /// Whether nothing of the statement is left.
    fn done(&self) -> bool {
        self.s.first().is_none_or(|&c| c == 59) || comment(self.s)
    }

    fn new(s: &'a [u16], state: Sequence, emit: &'e mut dyn FnMut(MermaidToken, usize)) -> Self {
        Self {
            s,
            blocks: state.blocks(),
            full: false,
            within: state.within(),
            emit,
        }
    }
    fn state(&self) -> LexerState {
        if self.full {
            LexerState::Text
        } else {
            LexerState::Sequence(Sequence::new(self.blocks, self.within))
        }
    }
    fn statements(&mut self) {
        while !self.s.is_empty() {
            self.next()
        }
    }
    /// Reads a statement, a separator or a comment.
    fn next(&mut self) {
        self.space();
        if comment(self.s) {
            return self.take(Comment, self.s.len());
        }
        if self.s.first() == Some(&59) {
            return self.take(Separator, 1);
        }
        match self.word() {
            Some((Word::Block(parts), width)) => {
                let Some(blocks) = self.blocks.open(parts) else {
                    self.full = true;
                    return self.take(Literal, self.s.len());
                };
                self.blocks = blocks;
                self.heading(Block, width)
            }
            Some((Word::Part(parts), width)) => {
                let fits = self.blocks.parts() == parts;
                self.heading(if fits { Section } else { Unexpected }, width)
            }
            Some((Word::End, width)) => {
                // Mermaid lets a statement follow without a `;`.
                return if self.blocks.depth() > 0 {
                    self.blocks = self.blocks.close();
                    self.take(BlockEnd, width)
                } else {
                    self.take(Unexpected, width)
                };
            }
            Some((Word::Create, width)) => {
                self.take(Participant, width);
                self.space();
                match self.word() {
                    Some((Word::Participant, width)) => self.participant(width),
                    _ => self.missing(MissingId),
                }
            }
            Some((Word::Participant, width)) => self.participant(width),
            Some((Word::One, width)) => {
                self.take(Keyword, width);
                self.space();
                self.id(Reference, MissingTarget);
            }
            Some((Word::Note, width)) => self.note(width),
            Some((Word::Autonumber, width)) => {
                self.take(Keyword, width);
                self.space();
                if self.at(b"off") {
                    self.take(Value, 3)
                } else {
                    for _ in 0..2 {
                        self.take(Value, number(self.s));
                        self.space()
                    }
                }
            }
            Some((Word::Kept, _)) => self.take(Literal, statement(self.s)),
            Some((Word::Title, _)) => self.title(),
            Some((Word::Accessible, _)) => match self.described() {
                Some(123) => self.braces(Within::Description),
                _ => self.take(Literal, self.s.len()),
            },
            Some(_) => {}
            None => self.message(),
        }
        self.rest()
    }
    /// The keyword of a block or a part, and its text.
    fn heading(&mut self, kind: MermaidToken, width: usize) {
        self.take(kind, width);
        self.space();
        self.text(Value, statement(self.s))
    }
    /// What Mermaid doesn't expect before the statement ends.
    fn rest(&mut self) {
        self.space();
        if !self.done() {
            self.text(Unexpected, statement(self.s).max(1))
        }
    }

    fn participant(&mut self, width: usize) {
        self.take(Participant, width);
        self.space();
        if self.id(Id, MissingId) {
            self.braces(Within::Config)
        } else {
            self.alias()
        }
    }
    /// The one participant of a statement. Its name can hold spaces, unless
    /// something follows it. Returns whether that is a `@{`.
    fn id(&mut self, kind: MermaidToken, missing: MermaidToken) -> bool {
        let all = until(self.s, ID);
        let word = self.s[..all].iter().position(|&c| space(c)).unwrap_or(all);
        let after = &self.s[word..];
        let more = &after[spaces(after)..];
        let alias = more.len() < after.len() && alias(more);
        // Mermaid takes no hyphen or `=` in a name before a `@{`.
        let config = starts(after, b"@{") && !self.s[..word].iter().any(|c| matches!(c, 45 | 61));
        if self.s.first() == Some(&35) && comment(self.s) || all == 0 {
            self.missing(missing);
            return false;
        }
        let width = match self.s.get(all) {
            _ if alias || config => word,
            None | Some(59) => all,
            // Mermaid takes what it can before a `#`, whose comment can hold the rest.
            Some(_) => {
                let hash = |&i: &usize| self.s[i] == 35 && comment(&self.s[i..]);
                (0..all).rev().find(hash).unwrap_or(all)
            }
        };
        self.text(kind, width);
        config
    }
    fn alias(&mut self) {
        self.space();
        if alias(self.s) {
            self.take(Keyword, 2);
            self.space();
            self.text(Label, statement(self.s))
        }
    }
    /// Text up to a `}`, which can be on a later line.
    fn braces(&mut self, within: Within) {
        match self.s.iter().position(|&c| c == 125) {
            Some(at) => {
                self.within = Within::Statements;
                self.take(Literal, at + 1);
                if within == Within::Config {
                    if self.s.first().is_some_and(|&c| space(c)) {
                        self.alias()
                    }
                    self.rest()
                }
            }
            None => {
                self.within = within;
                self.take(Literal, self.s.len())
            }
        }
    }
    fn note(&mut self, width: usize) {
        self.take(Note, width);
        self.space();
        let Some((place @ (Word::Over | Word::Beside), width)) = self.word() else {
            if self.done() {
                self.missing(MissingValue)
            }
            return;
        };
        self.take(Keyword, width);
        self.space();
        self.reference();
        if place == Word::Over && self.s.first() == Some(&44) {
            self.take(Comma, 1);
            self.space();
            self.reference()
        }
        self.label()
    }
    fn message(&mut self) {
        let sender = name(self.s) > 0;
        if sender {
            if self.reserved() {
                return;
            }
            self.reference();
        } else if self.arrow().is_some() {
            self.missing(MissingTarget)
        }
        let both = sender && self.mark(&[b"()"]);
        let Some(width) = self.arrow() else {
            if sender && self.done() {
                self.missing(MissingArrow)
            }
            return;
        };
        self.take(Arrow, width);
        self.space();
        // Mermaid takes no `+` or `-` when a `()` comes before the arrow.
        let marks: &[&[u8]] = &[b"()", b"+", b"-"];
        // A `-` before `x` or `)` starts another arrow there.
        if self.arrow().is_none() {
            self.mark(if both { &marks[..1] } else { marks });
        }
        let empty = self.done();
        self.reference();
        if !empty {
            self.label()
        }
    }
    fn arrow(&self) -> Option<usize> {
        ARROWS.iter().find(|a| starts(self.s, a)).map(|a| a.len())
    }
    fn mark(&mut self, marks: &[&[u8]]) -> bool {
        let mark = marks.iter().find(|m| starts(self.s, m));
        self.take(Mark, mark.map_or(0, |m| m.len()));
        self.space();
        mark.is_some()
    }
    /// Whether Mermaid reads what is next as something other than a name.
    fn reserved(&self) -> bool {
        match self.word() {
            // `A->>title:` is a message without text.
            Some((Word::Title, _)) => self.valued(),
            word => word.is_some() || number(self.s) > 0,
        }
    }
    fn reference(&mut self) {
        match name(self.s) {
            _ if self.done() => self.missing(MissingTarget),
            0 => self.missing(MissingTarget),
            width => self.text(
                if self.reserved() {
                    Unexpected
                } else {
                    Reference
                },
                width,
            ),
        }
    }
    /// The text of a message or a note, after its colon.
    fn label(&mut self) {
        if self.done() {
            return self.missing(MissingColon);
        }
        let end = statement(self.s);
        let before = until(&self.s[..end], b":");
        self.text(Unexpected, before);
        if before < end {
            self.take(Colon, 1);
            self.space();
            self.text(Label, statement(self.s))
        }
    }
    /// What follows `title`, and whether a `:` comes before it.
    fn value(&self) -> (&[u16], usize) {
        let colon = usize::from(self.s.get(5) == Some(&58));
        (&self.s[5 + colon..], colon)
    }
    /// Whether `title` has a value.
    fn valued(&self) -> bool {
        let (value, _) = self.value();
        value.first().is_some_and(|&c| space(c)) && statement(&value[1..]) > 0
    }
    fn title(&mut self) {
        let (_, colon) = self.value();
        self.take(Keyword, 5);
        self.take(Colon, colon);
        self.space();
        match statement(self.s) {
            0 => self.missing(MissingValue),
            width => self.text(Value, width),
        }
    }
    /// What follows `accTitle` or `accDescr`: a `:`, or the `{` of a description.
    fn described(&self) -> Option<u16> {
        let mark = self.s[8..].iter().copied().find(|&c| !space(c));
        mark.filter(|&c| c == 58 || c == 123 && !starts(self.s, b"accTitle"))
    }
}
