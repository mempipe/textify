//! Incremental YAML subset. Indentation and widths count UTF-16 units.
//!
//! One physical line is one node. A mapping entry, a sequence entry and a
//! document marker each open a branch, and the lines that belong to them are
//! inside it. In `- key: value` the entries on the lines below are children of
//! the `-` line, though YAML makes them siblings of `key`.
use textify_syntax::{Language, Lexer, Parser, Syntax, Token, TokenKind, TokenSink};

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
    /// A plain scalar that ends on its line.
    Scalar,
    /// A single-quoted or double-quoted scalar that ends on its line.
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
    /// Text outside the subset, kept as written.
    Unknown,
    Eol,
}
use YamlToken::*;
impl TokenKind for YamlToken {
    const ALL: &'static [Self] = &[
        Indent, Dash, Key, Colon, Space, Scalar, Quoted, Block, Text, Open, Close, Comma, Comment,
        Marker, Unknown, Eol,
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
/// What the lines after this one belong to.
///
/// Every line keeps two of these, and so does every line of a language that
/// embeds this one. An indentation or a depth past 255 counts as 255 to keep
/// them small.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Mode {
    #[default]
    Plain,
    /// A block scalar. Lines indented at least this far are its text.
    Scalar(u8),
    /// A flow collection, with the indentation it needs and its open brackets.
    Flow(u8, u8),
}
fn small(n: usize) -> u8 {
    n.min(255) as u8
}
#[derive(Clone, Copy)]
pub struct Yaml;
#[derive(Clone, Copy)]
pub struct YamlLexer;
#[derive(Clone, Copy)]
pub struct YamlParser;

const BOM: u16 = 0xfeff;
fn is(c: u16, set: &[u8]) -> bool {
    set.iter().any(|&x| u16::from(x) == c)
}
fn blank(c: u16) -> bool {
    is(c, b" \t")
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
fn trimmed(s: &[u16]) -> usize {
    s.len() - s.iter().rev().take_while(|&&c| blank(c)).count()
}
/// Whether `s` starts with a document marker, `---` or `...`.
fn marker(s: &[u16]) -> bool {
    (s.starts_with(&[45; 3]) || s.starts_with(&[46; 3])) && ends(s, 3)
}
/// The width of the quoted scalar that starts `s`, if it ends on this line.
fn quoted(s: &[u16]) -> Option<usize> {
    let (quote, mut i) = (s[0], 1);
    while i < s.len() {
        if quote == 34 && s[i] == 92 {
            i += 2
        } else if s[i] != quote {
            i += 1
        } else if quote == 39 && s.get(i + 1) == Some(&39) {
            i += 2
        } else {
            return Some(i + 1);
        }
    }
    None
}
/// The width of a block scalar header such as `|`, `>-` or `|2+`.
fn header(s: &[u16]) -> Option<usize> {
    let (mut n, mut chomp, mut indent) = (1, false, false);
    while let Some(&c) = s.get(n) {
        if is(c, b"+-") && !chomp {
            chomp = true
        } else if (49..=57).contains(&c) && !indent {
            indent = true
        } else {
            break;
        }
        n += 1
    }
    ends(s, n).then_some(n)
}
/// Where a plain scalar that starts `s` stops: before a comment or at the end.
fn plain(s: &[u16]) -> usize {
    let stop = (1..s.len()).find(|&i| s[i] == 35 && blank(s[i - 1]));
    trimmed(&s[..stop.unwrap_or(s.len())])
}
/// The width of the key that starts `s` and the position of its colon.
fn key(s: &[u16]) -> Option<(usize, usize)> {
    let width = match s[0] {
        34 | 39 => quoted(s)?,
        c if is(c, b"[]{},#&*!|>@`%") => return None,
        c if is(c, b"-?:") && ends(s, 1) => return None,
        _ => {
            let colon = (1..s.len())
                .find(|&i| (s[i] == 58 && ends(s, i + 1)) || (s[i] == 35 && blank(s[i - 1])))?;
            return (s[colon] == 58).then(|| (trimmed(&s[..colon]), colon));
        }
    };
    let colon = width + s[width..].iter().take_while(|&&c| blank(c)).count();
    (s.get(colon) == Some(&58) && ends(s, colon + 1)).then_some((width, colon))
}

/// Not generic over where its tokens go, so that every language that embeds
/// this one shares the same code.
struct Scan<'a> {
    line: &'a [u16],
    at: usize,
    emit: &'a mut dyn FnMut(YamlToken, usize),
}
impl<'a> Scan<'a> {
    fn take(&mut self, kind: YamlToken, width: usize) {
        (self.emit)(kind, width);
        self.at += width
    }
    fn rest(&self) -> &'a [u16] {
        &self.line[self.at..]
    }
    fn spaces(&mut self) -> usize {
        let n = self.rest().iter().take_while(|&&c| blank(c)).count();
        self.take(Space, n);
        n
    }
    /// What may follow a finished value: a comment after whitespace.
    fn tail(&mut self) {
        let comment = self.spaces() > 0 && self.rest().first() == Some(&35);
        let kind = if comment { Comment } else { Unknown };
        self.take(kind, self.rest().len())
    }
    fn word(&mut self, kind: YamlToken) {
        self.take(kind, plain(self.rest()));
        self.tail()
    }
    /// Anchors and tags are outside the subset. The node after them is still read.
    fn properties(&mut self) {
        while self.rest().first().is_some_and(|&c| is(c, b"&!")) {
            let n = self.rest().iter().take_while(|&&c| !blank(c)).count();
            self.take(Unknown, n);
            self.spaces();
        }
    }
    /// A line in block context, from its first character after the indentation.
    fn node(&mut self, mode: &mut Mode) {
        let start = self.at;
        // A byte order mark takes no column.
        let bom = usize::from(start == 0 && self.rest()[0] == BOM);
        if bom > 0 {
            self.take(Unknown, 1)
        }
        let s = self.rest();
        let Some(&first) = s.first() else { return };
        if first == 35 {
            return self.take(Comment, s.len());
        }
        // YAML doesn't indent with tabs, so the line has no place in the hierarchy.
        if first == 9 {
            return self.take(Unknown, s.len());
        }
        if start == 0 && marker(s) {
            self.take(Marker, 3);
            self.spaces();
            return self.value(0, mode);
        }
        // A value continues on lines indented past the last dash or key before it.
        let mut min = start;
        while self.rest().first() == Some(&45) && ends(self.rest(), 1) {
            min = self.at + 1 - bom;
            self.take(Dash, 1);
            self.spaces();
        }
        // An anchor or a tag before a key is where its entry starts.
        let entry = self.at;
        self.properties();
        if !self.rest().is_empty()
            && let Some((width, colon)) = key(self.rest())
        {
            min = entry + 1 - bom;
            self.take(Key, width);
            self.take(Space, colon - width);
            self.take(Colon, 1);
            self.spaces();
        }
        self.value(min, mode)
    }
    fn value(&mut self, min: usize, mode: &mut Mode) {
        self.properties();
        let s = self.rest();
        let Some(&first) = s.first() else { return };
        match first {
            35 => self.take(Comment, s.len()),
            124 | 62 => match header(s) {
                Some(n) => {
                    self.take(Block, n);
                    self.tail();
                    *mode = Mode::Scalar(small(min))
                }
                None => self.word(Unknown),
            },
            34 | 39 => match quoted(s) {
                Some(n) => {
                    self.take(Quoted, n);
                    self.tail()
                }
                None => self.take(Unknown, s.len()),
            },
            91 | 123 => {
                let depth = self.flow(0);
                if depth > 0 {
                    *mode = Mode::Flow(small(min), small(depth))
                }
            }
            c if is(c, b"*,]}@`%") || (is(c, b"-?:") && ends(s, 1)) => self.word(Unknown),
            _ => {
                let n = plain(s);
                // A second `key: ` on the line, which YAML rejects.
                let nested = (0..n).any(|i| s[i] == 58 && (i + 1 == n || blank(s[i + 1])));
                self.take(if nested { Unknown } else { Scalar }, n);
                self.tail()
            }
        }
    }
    /// The rest of the line inside a flow collection. Returns the brackets still open.
    fn flow(&mut self, mut depth: usize) -> usize {
        let mut after_quote = false;
        while let Some(&c) = self.rest().first() {
            let s = self.rest();
            let quote = std::mem::take(&mut after_quote);
            let stop = |i: usize| ends(s, i) || is(s[i], b",[]{}");
            if blank(c) {
                after_quote = quote;
                self.spaces();
            } else if c == 35 && (self.at == 0 || blank(self.line[self.at - 1])) {
                self.take(Comment, s.len())
            } else if is(c, b"[{") {
                depth += 1;
                self.take(Open, 1)
            } else if is(c, b"]}") {
                depth -= 1;
                self.take(Close, 1);
                if depth == 0 {
                    self.tail();
                    break;
                }
            } else if c == 44 {
                self.take(Comma, 1)
            } else if c == 58 && (quote || stop(1)) {
                self.take(Colon, 1)
            } else if is(c, b"\"'") {
                match quoted(s) {
                    Some(n) => {
                        after_quote = true;
                        self.take(Quoted, n)
                    }
                    None => self.take(Unknown, s.len()),
                }
            } else {
                let end = (1..s.len())
                    .find(|&i| {
                        is(s[i], b",[]{}")
                            || (s[i] == 58 && stop(i + 1))
                            || (s[i] == 35 && blank(s[i - 1]))
                    })
                    .unwrap_or(s.len());
                let kind = if is(c, b"&*!") { Unknown } else { Scalar };
                self.take(kind, trimmed(&s[..end]))
            }
        }
        depth
    }
}
impl YamlLexer {
    /// Lex one line for a language that embeds this one, which maps each token
    /// into its own kind.
    pub fn scan(self, src: &[u16], mode: &mut Mode, emit: &mut dyn FnMut(YamlToken, usize)) {
        let line = body(src);
        let indent = line.iter().take_while(|&&c| c == 32).count();
        let mut scan = Scan { line, at: 0, emit };
        // A marker ends its document, whatever was still open in it.
        let inside = if marker(line) { Mode::Plain } else { *mode };
        match inside {
            // A blank line ends nothing.
            _ if line[indent..].iter().all(|&c| blank(c)) => {
                scan.take(Indent, indent);
                scan.spaces();
            }
            Mode::Scalar(min) if indent >= min.into() => {
                scan.take(Indent, indent);
                scan.take(Text, line.len() - indent)
            }
            // A comment or a closing bracket may sit further left than the rest.
            Mode::Flow(min, depth) if indent >= min.into() || is(line[indent], b"]}#") => {
                scan.take(Indent, indent);
                let depth = scan.flow(depth.into());
                *mode = if depth > 0 {
                    Mode::Flow(min, small(depth))
                } else {
                    Mode::Plain
                }
            }
            _ => {
                *mode = Mode::Plain;
                scan.take(Indent, indent);
                scan.node(mode)
            }
        }
        (scan.emit)(Eol, src.len() - line.len())
    }
}
impl Lexer for YamlLexer {
    type State = Mode;
    type Kind = YamlToken;
    fn lex(self, src: &[u16], mode: &mut Mode, tokens: &mut TokenSink<YamlToken>) {
        self.scan(src, mode, &mut |k, w| tokens.emit(k, w))
    }
}
impl Parser for YamlParser {
    type State = ();
    type Token = YamlToken;
    type Kind = YamlSyntax;
    /// A sequence may sit at the indentation of its key, so an entry opens its
    /// branch one level above a dash at the same indentation.
    fn branch(self, s: &Syntax<YamlSyntax>) -> Option<usize> {
        match s.kind {
            YamlSyntax::Marker => Some(0),
            YamlSyntax::Entry => Some(2 * s.level + 1),
            YamlSyntax::Item => Some(2 * s.level + 2),
            _ => None,
        }
    }
    fn parse(self, _: &[u16], tokens: &[Token<YamlToken>], _: &mut ()) -> Syntax<YamlSyntax> {
        self.classify(tokens.iter().copied())
    }
}
impl YamlParser {
    /// Name the line that a language embedding this one has lexed with
    /// [`YamlLexer::scan`].
    pub fn classify(self, tokens: impl Iterator<Item = Token<YamlToken>>) -> Syntax<YamlSyntax> {
        let mut tokens = tokens.peekable();
        let level = match tokens.peek() {
            Some(t) if t.kind == Indent => t.width,
            _ => 0,
        };
        let mut kind = YamlSyntax::Trivia;
        for t in tokens {
            kind = match t.kind {
                Indent | Space | Comment | Eol => continue,
                Unknown => YamlSyntax::Unknown,
                Dash => YamlSyntax::Item,
                Key => YamlSyntax::Entry,
                Text => YamlSyntax::Text,
                Marker => YamlSyntax::Marker,
                _ => YamlSyntax::Value,
            };
            if t.kind != Unknown {
                break;
            }
        }
        Syntax { kind, level }
    }
}
impl Language for Yaml {
    type Token = YamlToken;
    type Syntax = YamlSyntax;
    type Lexer = YamlLexer;
    type Parser = YamlParser;
    fn lexer(self) -> YamlLexer {
        YamlLexer
    }
    fn parser(self) -> YamlParser {
        YamlParser
    }
}
