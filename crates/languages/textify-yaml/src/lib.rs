//! Incremental YAML subset. Indentation and widths count UTF-16 units.
//!
//! One physical line is one node. A mapping entry, a sequence entry and a
//! document marker each open a branch, and the lines that belong to them are
//! inside it. In `- key: value` the entries on the lines below are children of
//! the `-` line, though YAML makes them siblings of `key`.
//!
//! An error is only reported for text that other YAML parsers reject too. What
//! this one doesn't read is `Unknown`, and nothing below it is an error until a
//! line that is surely outside it.
use textify_syntax::{Language, Lexer, Place, Syntax, Token, TokenKind, TokenSink};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum YamlToken {
    Indent,
    /// The `-` of a sequence entry.
    Dash,
    /// A mapping key in block context, with its quotes if it has any.
    Key,
    Colon,
    Space,
    /// A plain scalar, or one line of it.
    Scalar,
    /// A single-quoted or double-quoted scalar, or a part of it. It is cut at the
    /// end of a line and at a `WrongEscape`.
    Quoted,
    /// The header of a block scalar, such as `|` or `>-`.
    Block,
    /// One line of a block scalar, after its indentation.
    Text,
    /// `[` or `{`.
    Open,
    /// `]` or `}`.
    Close,
    Comma,
    Comment,
    /// `---` or `...`.
    Marker,
    /// Text outside the subset, kept as written. It isn't an error.
    Unknown,
    Eol,
    /// Text where nothing can be, such as after a closing quote. Also a closing
    /// bracket of the wrong kind.
    Unexpected,
    /// A plain value that YAML can only read with quotes, such as `a: b` or `@a`.
    Unquoted,
    /// An escape that doesn't exist, in double quotes.
    WrongEscape,
    /// The indentation of a line that can't be at it. Has no width at column 0.
    WrongIndent,
    /// Before the line that shows that a quote was never closed.
    MissingQuote,
    /// The same for a bracket.
    MissingBracket,
    /// After text that is neither a key nor a value. When only the next line shows
    /// that, it is before that line.
    MissingColon,
}
use YamlToken::*;
impl TokenKind for YamlToken {
    const ALL: &'static [Self] = &[
        Indent,
        Dash,
        Key,
        Colon,
        Space,
        Scalar,
        Quoted,
        Block,
        Text,
        Open,
        Close,
        Comma,
        Comment,
        Marker,
        Unknown,
        Eol,
        Unexpected,
        Unquoted,
        WrongEscape,
        WrongIndent,
        MissingQuote,
        MissingBracket,
        MissingColon,
    ];
    fn id(self) -> u16 {
        self as u16
    }
    fn is_literal(self, _: &[u16]) -> bool {
        matches!(
            self,
            Indent | Dash | Colon | Space | Open | Close | Comma | Marker | Eol
        )
    }
    fn is_error(self) -> bool {
        self.id() > Eol.id()
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum YamlSyntax {
    /// `key: value`.
    Entry,
    /// `- value`, which may hold the first entry of a mapping.
    Item,
    /// A value, or part of one, on a line without a key or a dash.
    Value,
    /// A line of a block scalar. A blank line inside one is `Trivia`.
    Text,
    Marker,
    /// A blank line or a comment.
    Trivia,
    /// A line outside the subset.
    Unknown,
}
/// The columns where a mapping or a sequence is open. A line can only be at one of
/// these, or deeper than all of them.
///
/// Two bits for each of the first 15 columns, and two for what it can't tell.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Columns([u8; 4]);
const MAP: u32 = 1;
const SEQUENCE: u32 = 2;
/// Whether something is open at a later column than it has bits for.
const DEEP: u32 = 1 << 30;
/// Whether the lines deeper than the last column belong to `Unknown` text.
const UNREAD: u32 = 1 << 31;
const COLUMNS: usize = 15;
impl Columns {
    fn bits(self) -> u32 {
        u32::from_le_bytes(self.0)
    }
    fn at(self, column: usize) -> u32 {
        if column < COLUMNS {
            self.bits() >> (2 * column) & 3
        } else {
            0
        }
    }
    fn last(self) -> Option<usize> {
        let bits = self.bits() & !(DEEP | UNREAD);
        (bits > 0).then(|| bits.ilog2() as usize / 2)
    }
    fn has(self, flag: u32) -> bool {
        self.bits() & flag != 0
    }
    fn add(&mut self, bits: u32) {
        self.0 = (self.bits() | bits).to_le_bytes()
    }
    /// End what is deeper than `column`.
    fn end(&mut self, column: usize) {
        if column < COLUMNS {
            self.0 = (self.bits() & ((4 << (2 * column)) - 1)).to_le_bytes()
        }
    }
    fn open(&mut self, column: usize, kinds: u32) {
        if column < COLUMNS {
            let before = self.bits() & ((1 << (2 * column)) - 1);
            self.0 = (before | kinds << (2 * column)).to_le_bytes()
        } else {
            self.add(DEEP)
        }
    }
}

/// What the next line can be.
///
/// The first number is the indentation that a line needs to go on with what is
/// open. The second has a bit for each open bracket, after a first one that is
/// always set. It is 0 if there are more than fit.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Mode {
    /// Nothing yet in this document. A byte order mark can still come.
    #[default]
    Start,
    /// The value of the last key or dash.
    Value,
    /// Not a value, because the last one is complete.
    Done,
    /// More of a plain scalar.
    Plain(u8),
    /// The first text of a block scalar, which decides the indentation of the rest.
    Block(u8),
    Text(u8),
    Single(u8, u8),
    Double(u8, u8),
    Flow(u8, u8),
    /// The same, after plain text that the next line can go on with.
    Words(u8, u8),
}

/// What the lines after this one belong to.
///
/// Every line keeps two of these, and so does every line of a language that
/// embeds this one. An indentation past 255 counts as 255 to keep them small.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct State {
    open: Columns,
    mode: Mode,
}
impl State {
    /// Before the first line.
    pub const START: Self = Self {
        open: Columns([0; 4]),
        mode: Mode::Start,
    };
    /// The indentation that the value of the last key or dash needs.
    fn inside(&self) -> usize {
        self.open.last().map_or(0, |column| column + 1)
    }
}
fn small(n: usize) -> u8 {
    n.min(255) as u8
}
#[derive(Clone, Copy)]
pub struct Yaml;

const BOM: u16 = 0xfeff;
fn is(c: u16, set: &[u8]) -> bool {
    set.iter().any(|&x| u16::from(x) == c)
}
fn blank(c: u16) -> bool {
    is(c, b" \t")
}
fn blanks(s: &[u16]) -> usize {
    s.iter().take_while(|&&c| blank(c)).count()
}
fn body(line: &[u16]) -> &[u16] {
    if let Some(s) = line.strip_suffix(&[10]) {
        s.strip_suffix(&[13]).unwrap_or(s)
    } else {
        line
    }
}
/// Whether `s[i]` is past the end or whitespace, which is what ends an indicator.
fn ends(s: &[u16], i: usize) -> bool {
    s.get(i).is_none_or(|&c| blank(c))
}
/// Whether `s` starts with this indicator.
fn indicator(s: &[u16], c: u8) -> bool {
    s.first() == Some(&c.into()) && ends(s, 1)
}
fn trimmed(s: &[u16]) -> usize {
    s.len() - s.iter().rev().take_while(|&&c| blank(c)).count()
}
/// Whether `s` starts with a document marker, `---` or `...`.
fn marker(s: &[u16]) -> bool {
    (s.starts_with(&[45; 3]) || s.starts_with(&[46; 3])) && ends(s, 3)
}
/// The width up to the closing quote, itself included, if it is on this line.
fn closing(s: &[u16], double: bool) -> Option<usize> {
    let quote = if double { 34 } else { 39 };
    let mut i = 0;
    while i < s.len() {
        if double && s[i] == 92 {
            i += 2
        } else if s[i] != quote {
            i += 1
        } else if !double && s.get(i + 1) == Some(&39) {
            i += 2
        } else {
            return Some(i + 1);
        }
    }
    None
}
/// The width of the quoted scalar that starts `s`, if it ends on this line.
fn quoted(s: &[u16]) -> Option<usize> {
    closing(&s[1..], s[0] == 34).map(|n| n + 1)
}
/// The width of an escape, and whether YAML has it. `s` starts with its backslash.
fn escape(s: &[u16]) -> (usize, bool) {
    let digits = match s.get(1) {
        Some(120) => 2,
        Some(117) => 4,
        Some(85) => 8,
        // At the end of a line it joins the next one.
        None => return (1, true),
        // Not half of a character.
        Some(0xd800..=0xdbff) if matches!(s.get(2), Some(0xdc00..=0xdfff)) => return (3, false),
        Some(&c) => return (2, is(c, b"0abt\tnvfre \"/\\N_LP")),
    };
    let hex = |c: &&u16| char::from_u32(u32::from(**c)).is_some_and(|c| c.is_ascii_hexdigit());
    let found = s[2..].iter().take(digits).take_while(hex).count();
    (2 + found, found == digits)
}
/// The width of a block scalar header such as `|`, `>-` or `|2+`, and its digit.
fn header(s: &[u16]) -> Option<(usize, Option<usize>)> {
    let (mut n, mut chomp, mut indent) = (1, false, None);
    while let Some(&c) = s.get(n) {
        if is(c, b"+-") && !chomp {
            chomp = true
        } else if (49..=57).contains(&c) && indent.is_none() {
            indent = Some(usize::from(c - 48))
        } else {
            break;
        }
        n += 1
    }
    ends(s, n).then_some((n, indent))
}
/// Where a plain scalar that starts `s` stops: before a comment or at the end.
fn plain(s: &[u16]) -> usize {
    let stop = (1..s.len()).find(|&i| s[i] == 35 && blank(s[i - 1]));
    trimmed(&s[..stop.unwrap_or(s.len())])
}
/// Whether a plain scalar has a `: ` in it, which makes it a key.
fn nested(s: &[u16]) -> bool {
    (0..s.len()).any(|i| s[i] == 58 && ends(s, i + 1))
}
/// The width of the key that starts `s` and the position of its colon.
fn key(s: &[u16]) -> Option<(usize, usize)> {
    let width = match *s.first()? {
        34 | 39 => quoted(s)?,
        c if is(c, b"[]{},#&*!|>@`%") => return None,
        c if is(c, b"-?:") && ends(s, 1) => return None,
        _ => {
            let colon = (1..s.len())
                .find(|&i| (s[i] == 58 && ends(s, i + 1)) || (s[i] == 35 && blank(s[i - 1])))?;
            return (s[colon] == 58).then(|| (trimmed(&s[..colon]), colon));
        }
    };
    let colon = width + blanks(&s[width..]);
    (s.get(colon) == Some(&58) && ends(s, colon + 1)).then_some((width, colon))
}
/// Whether `s` starts with `? key`, `: value` or an alias that is a key.
fn explicit(s: &[u16]) -> bool {
    let s = &s[properties(s)..];
    let alias = s.first() == Some(&42) && nested(&s[..plain(s)]);
    alias || indicator(s, b'?') || indicator(s, b':')
}
/// The width of the anchors and tags that start `s`, and the space after them.
fn properties(s: &[u16]) -> usize {
    let mut n = 0;
    while s.get(n).is_some_and(|&c| is(c, b"&!")) {
        n += s[n..].iter().take_while(|&&c| !blank(c)).count();
        n += blanks(&s[n..])
    }
    n
}

/// Whether `s` starts with a key, which an anchor or a tag can be before.
fn keyed(s: &[u16]) -> bool {
    key(&s[properties(s)..]).is_some()
}

/// Not generic over where its tokens go, so that every language that embeds
/// this one shares the same code.
struct Scan<'a> {
    line: &'a [u16],
    at: usize,
    state: &'a mut State,
    emit: &'a mut dyn FnMut(YamlToken, usize),
}
impl<'a> Scan<'a> {
    fn take(&mut self, kind: YamlToken, width: usize) {
        if width > 0 {
            (self.emit)(kind, width);
            self.at += width
        }
    }
    fn missing(&mut self, kind: YamlToken) {
        (self.emit)(kind, 0)
    }
    fn rest(&self) -> &'a [u16] {
        &self.line[self.at..]
    }
    fn unknown(&mut self) {
        self.take(Unknown, self.rest().len())
    }
    fn spaces(&mut self) -> usize {
        let n = blanks(self.rest());
        self.take(Space, n);
        n
    }
    /// What may follow a finished value: a comment after whitespace.
    fn tail(&mut self, min: usize) {
        self.state.mode = Mode::Done;
        let spaces = self.spaces();
        let s = self.rest();
        match s.first() {
            None => {}
            Some(35) if spaces > 0 => self.take(Comment, s.len()),
            // Some parsers take it for a comment.
            Some(35) => self.unknown(),
            Some(_) => self.word(Unexpected, min),
        }
    }
    /// Text up to a comment. More of it can follow on the next lines.
    fn word(&mut self, kind: YamlToken, min: usize) {
        self.take(kind, plain(self.rest()));
        self.spaces();
        let comment = self.rest().len();
        self.take(Comment, comment);
        self.state.mode = if comment > 0 {
            Mode::Done
        } else {
            Mode::Plain(small(min))
        }
    }
    /// Part of a quoted scalar or a key, cut where an escape is wrong.
    fn string(&mut self, kind: YamlToken, width: usize, double: bool) {
        let end = self.at + width;
        let mut i = self.at;
        while double && i < end {
            if self.line[i] != 92 {
                i += 1;
                continue;
            }
            let (width, known) = escape(&self.line[i..end]);
            if !known {
                self.take(kind, i - self.at);
                self.take(WrongEscape, width)
            }
            i += width
        }
        self.take(kind, end - self.at)
    }
    /// Anchors and tags are outside the subset. The node after them is still read.
    fn properties(&mut self) {
        while self.rest().first().is_some_and(|&c| is(c, b"&!")) {
            let n = self.rest().iter().take_while(|&&c| !blank(c)).count();
            self.take(Unknown, n);
            self.spaces();
        }
    }
    fn line(&mut self) {
        // A byte order mark takes no column.
        if self.state.mode == Mode::Start && self.line.first() == Some(&BOM) {
            self.take(Unknown, 1);
            self.line = self.rest();
            self.at = 0
        }
        // It ends a line in YAML, but not here. So what the line has isn't known.
        if self.line.contains(&13) {
            self.state.open = Columns::default();
            return self.unread();
        }
        let column = self.line.iter().take_while(|&&c| c == 32).count();
        let text = &self.line[column..];
        // A blank line ends nothing.
        if blanks(text) == text.len() {
            self.take(Indent, column);
            self.spaces();
            return;
        }
        // A marker ends its document, whatever was still open in it.
        if marker(self.line) {
            if let Some(kind) = Yaml.end(self.state) {
                self.missing(kind)
            }
            *self.state = State::START;
            self.take(Marker, 3);
            self.spaces();
            if text[0] == 45 {
                self.value(0, true)
            } else if self.rest().first() == Some(&35) {
                self.take(Comment, self.rest().len())
            } else {
                self.unknown()
            }
            return;
        }
        // A quote or a bracket can close on any line, so only one that looks like
        // an entry shows that it was forgotten. After a tab it can't be one.
        let entry = || !blank(text[0]) && (indicator(text, b'-') || keyed(text) || explicit(text));
        let within = |min: u8| column >= min.into() || !entry();
        match self.state.mode {
            Mode::Block(min) | Mode::Text(min) if column >= min.into() => {
                if self.state.mode == Mode::Block(min) {
                    self.state.mode = Mode::Text(small(column))
                }
                self.take(Indent, column);
                return self.take(Text, text.len());
            }
            Mode::Single(min, open) if within(min) => {
                self.take(Indent, column);
                return self.quote(min.into(), open.into(), false);
            }
            Mode::Double(min, open) if within(min) => {
                self.take(Indent, column);
                return self.quote(min.into(), open.into(), true);
            }
            Mode::Flow(min, open) if within(min) => {
                self.take(Indent, column);
                return self.flow(min.into(), open.into(), Open);
            }
            Mode::Words(min, open) if within(min) => {
                self.take(Indent, column);
                return self.flow(min.into(), open.into(), Scalar);
            }
            Mode::Plain(min) if column >= min.into() && text[0] != 35 => {
                if !nested(&text[..plain(text)]) {
                    self.take(Indent, column);
                    return self.word(Scalar, min.into());
                }
            }
            _ => {
                if let Some(kind) = Yaml.end(self.state) {
                    self.missing(kind)
                }
            }
        }
        let tabs = blanks(text);
        let comment = text[tabs] == 35;
        // A comment ends a plain scalar. After a tab saphyr-parser goes on with it.
        if !matches!(self.state.mode, Mode::Start | Mode::Value) && !(comment && tabs > 0) {
            self.state.mode = Mode::Done
        }
        if comment {
            self.take(Indent, column);
            self.spaces();
            return self.take(Comment, self.rest().len());
        }
        self.node(column, tabs)
    }
    /// A line in block context, with this many tabs after its indentation.
    fn node(&mut self, column: usize, tabs: usize) {
        let text = &self.line[column..];
        let open = self.state.open;
        let last = open.last();
        let dash = indicator(text, b'-');
        let entry = !dash && keyed(text);
        let at = open.at(column);
        let outside = last.is_some_and(|last| column < last);
        let next = dash && at & SEQUENCE > 0 || entry && at & MAP > 0;
        if open.has(UNREAD) && !next && !(outside && (dash || entry)) {
            self.take(Indent, column);
            return self.unknown();
        }
        if tabs > 0 {
            // YAML doesn't indent with tabs. They are only space in front of a value
            // that has enough spaces.
            let done = self.state.mode == Mode::Done;
            if last.is_some_and(|last| column <= last || done) {
                self.take(WrongIndent, column + tabs)
            } else {
                self.take(Indent, column);
                if last.is_none() && key(&text[tabs..]).is_some() {
                    // saphyr-parser reads this if it is the only entry.
                    self.state.open.open(0, MAP)
                }
            }
            self.state.open.add(UNREAD);
            return self.unknown();
        }
        if self.state.mode == Mode::Start && text[0] == 37 {
            return self.unknown();
        }
        if explicit(text) {
            self.take(Indent, column);
            self.state.open.open(column, MAP);
            return self.unread();
        }
        let ended = outside || column < COLUMNS && open.has(DEEP);
        let expected = matches!(self.state.mode, Mode::Start | Mode::Value) && !ended;
        let deeper = last.is_none_or(|last| column > last);
        let fits = column >= COLUMNS && open.has(DEEP)
            || expected && deeper
            || next
            || dash && expected && at & MAP > 0;
        if !dash && !entry {
            return self.text(column, fits);
        }
        // js-yaml reads a dash further left than an empty item as the next one.
        if fits || dash && outside && self.state.mode == Mode::Value {
            self.take(Indent, column)
        } else if last.is_none() {
            // What came before was text, not an entry.
            self.missing(MissingColon);
            self.take(Indent, column)
        } else if column > 0 {
            self.take(WrongIndent, column)
        } else {
            self.missing(WrongIndent)
        }
        // A sequence can be at the column of its key, and ends at the next key.
        // After a mistake both stay, or the next line would be one too.
        let mut kept = if dash || !fits { at } else { 0 };
        let mut min = column + 1;
        let mut tab = false;
        while indicator(self.rest(), b'-') {
            let kept = std::mem::take(&mut kept);
            self.state.open.open(self.at, SEQUENCE | kept);
            min = self.at + 1;
            self.take(Dash, 1);
            tab |= self.rest().first() == Some(&9);
            self.spaces();
        }
        if explicit(self.rest()) {
            return self.unread();
        }
        // An anchor or a tag before a key is where its entry starts.
        let start = self.at;
        self.properties();
        if let Some((width, colon)) = key(self.rest()) {
            self.state.open.open(start, MAP | kept);
            min = start + 1;
            let double = self.rest()[0] == 34;
            self.string(Key, width, double);
            self.take(Space, colon - width);
            self.take(Colon, 1);
            self.spaces();
        }
        if tab {
            self.state.open.add(UNREAD)
        }
        self.value(min, false)
    }
    /// The rest of the line and the deeper ones below it are outside the subset.
    fn unread(&mut self) {
        self.state.open.add(UNREAD);
        self.state.mode = Mode::Value;
        self.unknown()
    }
    /// A line that is neither a key nor a dash. `fits` is whether it can be a value.
    fn text(&mut self, column: usize, fits: bool) {
        let min = if self.state.open.has(DEEP) {
            column
        } else {
            self.state.inside()
        };
        self.take(Indent, column);
        let s = self.rest();
        let in_map = self.state.open.at(column) & MAP > 0;
        if is(s[0], b"[{") && (fits || in_map) {
            self.state.open.end(column);
            self.flow(if fits { min } else { column + 1 }, 1, Open);
            if self.state.open.has(UNREAD) {
                self.state.open.open(column, MAP);
                self.state.open.add(UNREAD)
            }
            return;
        }
        if fits {
            return self.value(min, false);
        }
        self.state.open.end(column);
        let min = self.state.inside();
        if !in_map {
            return self.word(Unexpected, min);
        }
        self.properties();
        let s = self.rest();
        let end = match s.first() {
            None => return,
            Some(34 | 39) => quoted(s),
            Some(&c) if is(c, b"#*!&|>@`%,]}") => None,
            Some(_) => Some(plain(s)),
        };
        let Some(end) = end else {
            return self.value(min, false);
        };
        if is(s[0], b"\"'") {
            self.string(Quoted, end, s[0] == 34)
        } else {
            self.take(Scalar, end)
        }
        let after = &s[end..];
        let n = blanks(after);
        if n == after.len() || n > 0 && after[n] == 35 {
            self.missing(MissingColon)
        }
        self.tail(min);
        if self.state.mode == Mode::Done && n == after.len() {
            self.state.mode = Mode::Plain(small(min))
        }
    }
    fn value(&mut self, min: usize, marker: bool) {
        self.state.mode = Mode::Value;
        self.properties();
        let s = self.rest();
        let Some(&first) = s.first() else { return };
        match first {
            35 => self.take(Comment, s.len()),
            124 | 62 => match header(s) {
                Some((n, digit)) => {
                    self.take(Block, n);
                    self.tail(min);
                    if self.state.mode == Mode::Done {
                        self.state.mode = match digit {
                            Some(digit) => Mode::Text(small(min.saturating_sub(1) + digit)),
                            None => Mode::Block(small(min)),
                        }
                    }
                }
                None => self.word(Unquoted, min),
            },
            34 | 39 => match quoted(s) {
                Some(n) => {
                    self.string(Quoted, n, first == 34);
                    self.tail(min)
                }
                None => self.opened(min, 1, first == 34),
            },
            91 | 123 => self.flow(min, 1, Open),
            42 => self.word(Unknown, min),
            c if is(c, b",]}@`%") || (is(c, b"-?:") && ends(s, 1)) => self.word(Unquoted, min),
            _ => {
                let kind = match nested(&s[..plain(s)]) {
                    false => Scalar,
                    // Some parsers read an entry here.
                    true if marker => Unknown,
                    true => Unquoted,
                };
                self.word(kind, min)
            }
        }
    }
    /// A quoted scalar that doesn't end on this line, where it starts.
    fn opened(&mut self, min: usize, open: u64, double: bool) {
        let quote = if double { Mode::Double } else { Mode::Single };
        self.state.mode = quote(small(min), brackets(open));
        self.string(Quoted, self.rest().len(), double)
    }
    /// The next line of one, which may end it.
    fn quote(&mut self, min: usize, open: u64, double: bool) {
        let Some(n) = closing(self.rest(), double) else {
            return self.string(Quoted, self.rest().len(), double);
        };
        self.string(Quoted, n, double);
        if open == 1 {
            self.tail(min)
        } else {
            self.flow(min, open, Quoted)
        }
    }
    /// The rest of the line inside a flow collection. `last` is what came before it.
    fn flow(&mut self, min: usize, mut open: u64, mut last: YamlToken) {
        while let Some(&c) = self.rest().first() {
            let s = self.rest();
            let stop = |i: usize| ends(s, i) || is(s[i], b",[]{}");
            if blank(c) {
                self.spaces();
                continue;
            }
            let before = std::mem::replace(&mut last, Open);
            if c == 35 && (self.at == 0 || blank(self.line[self.at - 1])) {
                self.take(Comment, s.len())
            } else if is(c, b"[{") {
                open = if open >> 63 > 0 { 0 } else { open << 1 };
                open |= u64::from(open > 0 && c == 123);
                self.take(Open, 1)
            } else if is(c, b"]}") {
                let fits = open == 0 || open & 1 == u64::from(c == 125);
                self.take(if fits { Close } else { Unexpected }, 1);
                open >>= 1;
                if open == 1 {
                    let after = &self.rest()[blanks(self.rest())..];
                    // A collection can be a key.
                    return if indicator(after, b':') {
                        self.unread()
                    } else {
                        self.tail(min)
                    };
                }
            } else if c == 44 {
                self.take(Comma, 1)
            } else if c == 58 && (before == Quoted || stop(1)) {
                self.take(Colon, 1)
            } else if is(c, b"\"'") && before != Scalar {
                let Some(n) = quoted(s) else {
                    return self.opened(min, open, c == 34);
                };
                last = Quoted;
                self.string(Quoted, n, c == 34)
            } else if before != Scalar && (is(c, b"&!") || c == 63 && stop(1)) {
                // The node after it is still read.
                // A tag in `!<…>` can have commas.
                let full = s.starts_with(&[33, 60]);
                let end = (1..s.len()).find(|&i| if full { s[i - 1] == 62 } else { stop(i) });
                self.take(Unknown, end.unwrap_or(s.len()))
            } else {
                let end = (1..s.len())
                    .find(|&i| {
                        is(s[i], b",[]{}")
                            || (s[i] == 58 && stop(i + 1))
                            || (s[i] == 35 && blank(s[i - 1]))
                    })
                    .unwrap_or(s.len());
                let kind = if before == Scalar {
                    Scalar
                } else if c == 42 {
                    Unknown
                } else if is(c, b"@`%") {
                    Unquoted
                } else {
                    Scalar
                };
                last = Scalar;
                self.take(kind, trimmed(&s[..end]))
            }
        }
        let mode = if last == Scalar {
            Mode::Words
        } else {
            Mode::Flow
        };
        self.state.mode = mode(small(min), brackets(open))
    }
}
/// The open brackets as a line keeps them.
fn brackets(open: u64) -> u8 {
    u8::try_from(open).unwrap_or(0)
}
impl Yaml {
    /// Lex one line for a language that embeds this one, which maps each token
    /// into its own kind. An error without a width is missing syntax.
    pub fn scan(self, src: &[u16], state: &mut State, emit: &mut dyn FnMut(YamlToken, usize)) {
        let line = body(src);
        let mut scan = Scan {
            line,
            at: 0,
            state,
            emit,
        };
        scan.line();
        (scan.emit)(Eol, src.len() - line.len())
    }
}
impl Lexer for Yaml {
    type State = State;
    type Kind = YamlToken;
    fn lex(self, src: &[u16], state: &mut State, tokens: &mut TokenSink<YamlToken>) {
        self.scan(src, state, &mut |k, w| match w == 0 && k.is_error() {
            true => tokens.missing(k),
            false => tokens.emit(k, w),
        })
    }
    fn end(self, state: &State) -> Option<YamlToken> {
        match state.mode {
            Mode::Single(..) | Mode::Double(..) => Some(MissingQuote),
            // With more brackets than it has bits for, it can't tell.
            Mode::Flow(_, open) | Mode::Words(_, open) if open > 0 => Some(MissingBracket),
            _ => None,
        }
    }
}
impl Yaml {
    /// Name the line that a language embedding this one has lexed with
    /// [`Yaml::scan`].
    pub fn classify(self, tokens: impl Iterator<Item = Token<YamlToken>>) -> Syntax<YamlSyntax> {
        let mut level = 0;
        let mut kind = YamlSyntax::Trivia;
        let mut mark = false;
        for t in tokens {
            // Only a byte order mark has a comment right after it.
            if std::mem::take(&mut mark) && t.kind == Comment {
                kind = YamlSyntax::Trivia
            }
            kind = match t.kind {
                Indent | WrongIndent => {
                    level = t.width;
                    continue;
                }
                Space | Comment | Eol | MissingQuote | MissingBracket | MissingColon => continue,
                Unknown | Unexpected | Unquoted => {
                    mark = t.width == 1;
                    kind = YamlSyntax::Unknown;
                    continue;
                }
                Dash => YamlSyntax::Item,
                Key => YamlSyntax::Entry,
                Text => YamlSyntax::Text,
                Marker => YamlSyntax::Marker,
                _ => YamlSyntax::Value,
            };
            break;
        }
        Syntax { kind, level }
    }
}
impl Language for Yaml {
    type Token = YamlToken;
    type Syntax = YamlSyntax;
    type Lexer = Self;
    fn lexer(self) -> Self {
        self
    }
    fn parse(self, _: &[u16], tokens: &[Token<YamlToken>]) -> Syntax<YamlSyntax> {
        self.classify(tokens.iter().copied())
    }
    /// A sequence may sit at the indentation of its key, so an entry opens its
    /// branch one level above a dash at the same indentation.
    fn place(self, s: &Syntax<YamlSyntax>, _: &State, _: &State) -> Place {
        match s.kind {
            YamlSyntax::Marker => Place::Opens(0),
            YamlSyntax::Entry => Place::Opens(2 * s.level + 1),
            YamlSyntax::Item => Place::Opens(2 * s.level + 2),
            _ => Place::Stays,
        }
    }
}
