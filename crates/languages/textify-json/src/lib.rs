//! Lossless recursive JSON grammar. All offsets and token widths use UTF-16.
use textify_syntax::{
    TokenKind,
    nested::{self, Builder, Grammar, Green, Kind, Recovered, Window},
};
#[derive(Debug, Clone, Copy)]
pub struct Json;
pub type Document = nested::Document<Json>;
pub type Node = Green<Json>;
pub type Cursor<'a> = nested::Red<'a, Json>;
pub const MAX_DEPTH: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum JsonToken {
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Colon,
    String,
    Number,
    True,
    False,
    Null,
    Whitespace,
    Invalid,
    MissingKey,
    MissingValue,
    MissingColon,
    MissingComma,
    MissingBrace,
    MissingBracket,
}
use JsonToken::*;
impl TokenKind for JsonToken {
    const ALL: &'static [Self] = &[
        LBrace,
        RBrace,
        LBracket,
        RBracket,
        Comma,
        Colon,
        String,
        Number,
        True,
        False,
        Null,
        Whitespace,
        Invalid,
        MissingKey,
        MissingValue,
        MissingColon,
        MissingComma,
        MissingBrace,
        MissingBracket,
    ];
    fn id(self) -> u16 {
        self as u16
    }
    fn is_error(self) -> bool {
        self as u16 >= Invalid as u16
    }
    fn is_literal(self, _: &[u16]) -> bool {
        !matches!(self, String | Number | Whitespace | Invalid)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JsonNode {
    Root,
    Object,
    Array,
    Member,
    Fragment,
    Error,
}
use JsonNode::*;
#[derive(Clone, Copy)]
pub enum Entry {
    Document,
    Value,
    Key,
    Property,
    Items { object: bool, allow_empty: bool },
}
type Input<'a> = Builder<'a, Json>;
type Parsed = Result<(), usize>;

fn whitespace(b: &mut Input) {
    let n = b
        .remaining()
        .iter()
        .take_while(|&&u| matches!(u, 9 | 10 | 13 | 32))
        .count();
    if n != 0 {
        b.token(Whitespace, n)
    }
}
fn punct(b: &mut Input, c: u16, k: JsonToken) -> Parsed {
    if b.peek() != Some(c) {
        return Err(b.position());
    }
    b.token(k, 1);
    Ok(())
}
fn string(b: &mut Input) -> Parsed {
    let s = b.remaining();
    let start = b.position();
    if s.first() != Some(&34) {
        return Err(start);
    }
    let mut i = 1;
    while let Some(&c) = s.get(i) {
        match c {
            0..=31 => return Err(start + i),
            34 => {
                b.token(String, i + 1);
                return Ok(());
            }
            92 => {
                i += 1;
                match s.get(i).copied() {
                    Some(34 | 47 | 92 | 98 | 102 | 110 | 114 | 116) => {}
                    Some(117) => {
                        for _ in 0..4 {
                            i += 1;
                            if !matches!(s.get(i), Some(48..=57 | 65..=70 | 97..=102)) {
                                return Err(start + i);
                            }
                        }
                    }
                    _ => return Err(start + i),
                }
            }
            _ => (),
        }
        i += 1
    }
    Err(start + i)
}
fn number(b: &mut Input) -> Parsed {
    let s = b.remaining();
    let mut i = usize::from(s.first() == Some(&45));
    let digits = |i: &mut usize| -> Parsed {
        let a = *i;
        while matches!(s.get(*i), Some(48..=57)) {
            *i += 1
        }
        if *i == a {
            Err(b.position() + a)
        } else {
            Ok(())
        }
    };
    if s.get(i) == Some(&48) {
        i += 1
    } else {
        digits(&mut i)?
    }
    if s.get(i) == Some(&46) {
        i += 1;
        digits(&mut i)?
    }
    if matches!(s.get(i), Some(69 | 101)) {
        i += 1;
        if matches!(s.get(i), Some(43 | 45)) {
            i += 1
        }
        digits(&mut i)?
    }
    b.token(Number, i);
    Ok(())
}
fn keyword(b: &mut Input, word: &[u8], kind: JsonToken) -> Parsed {
    for (i, &c) in word.iter().enumerate() {
        if b.remaining().get(i).copied() != Some(c as u16) {
            return Err(b.position() + i);
        }
    }
    b.token(kind, word.len());
    Ok(())
}
fn member(b: &mut Input, depth: usize) -> Parsed {
    b.start();
    string(b)?;
    whitespace(b);
    punct(b, 58, Colon)?;
    whitespace(b);
    value(b, depth)?;
    b.finish(Member);
    Ok(())
}
fn list(b: &mut Input, depth: usize, object: bool, empty: bool, stop: Option<u16>) -> Parsed {
    whitespace(b);
    if empty && b.peek() == stop {
        return Ok(());
    }
    loop {
        if object {
            member(b, depth)?
        } else {
            value(b, depth)?
        }
        whitespace(b);
        if b.peek() == stop {
            return Ok(());
        }
        punct(b, 44, Comma)?;
        whitespace(b);
    }
}
fn value(b: &mut Input, depth: usize) -> Parsed {
    match b.peek() {
        Some(123 | 91) => {
            if depth >= MAX_DEPTH {
                return Err(b.position());
            }
            let object = b.peek() == Some(123);
            let (group, open, close, end) = if object {
                (Object, LBrace, RBrace, 125)
            } else {
                (Array, LBracket, RBracket, 93)
            };
            b.start();
            b.token(open, 1);
            list(b, depth + 1, object, true, Some(end))?;
            punct(b, end, close)?;
            b.finish(group);
            Ok(())
        }
        Some(34) => string(b),
        Some(45 | 48..=57) => number(b),
        Some(116) => keyword(b, b"true", True),
        Some(102) => keyword(b, b"false", False),
        Some(110) => keyword(b, b"null", Null),
        _ => Err(b.position()),
    }
}
fn depth(groups: &[JsonNode]) -> usize {
    let nested = groups.iter().filter(|g| matches!(g, Object | Array));
    nested.count()
}
impl Grammar for Json {
    type Token = JsonToken;
    type Node = JsonNode;
    type Entry = Entry;
    fn root(self) -> Entry {
        Entry::Document
    }
    fn error_kinds(self) -> (JsonNode, JsonToken) {
        (Error, Invalid)
    }
    fn parse(self, e: Entry, groups: &[JsonNode], b: &mut Input) -> Parsed {
        let depth = depth(groups);
        match e {
            Entry::Document => {
                b.start();
                whitespace(b);
                value(b, depth)?;
                whitespace(b);
                b.finish(Root)
            }
            Entry::Value => value(b, depth)?,
            Entry::Key => string(b)?,
            Entry::Property => member(b, depth)?,
            Entry::Items {
                object,
                allow_empty,
            } => {
                b.start();
                list(b, depth, object, allow_empty, None)?;
                b.finish(Fragment)
            }
        }
        Ok(())
    }
    fn recover(self, e: Entry, groups: &[JsonNode], b: &mut Input) -> Recovered {
        let depth = depth(groups);
        let count = |n| groups.iter().filter(|&&g| g == n).count();
        let mut r = Recovery {
            braces: count(Object),
            brackets: count(Array),
            last: groups.iter().find_map(|g| match g {
                Object => Some(125),
                Array => Some(93),
                _ => None,
            }),
            ..Default::default()
        };
        b.start();
        match e {
            Entry::Document => {
                whitespace(b);
                r.last = match b.peek() {
                    Some(123) => Some(125),
                    Some(91) => Some(93),
                    _ => None,
                };
                recover_value(b, depth, &mut r);
                whitespace(b);
                r.skip_unmatched(b, false);
                if !b.remaining().is_empty() {
                    b.issue(Invalid, b.remaining().len())
                }
                b.finish(Root)
            }
            Entry::Items {
                object,
                allow_empty,
            } => {
                recover_list(b, depth, object, allow_empty, None, &mut r);
                b.finish(Fragment)
            }
            _ => return Recovered::No,
        }
        if r.cut && b.after().is_some() {
            Recovered::Unfinished
        } else {
            Recovered::Yes
        }
    }
    fn restart(self, p: &Node, index: usize) -> Option<Entry> {
        let child = p.child(index)?.1.kind();
        // Text after the outermost value changes how its bracket is read.
        if p.kind() == Kind::Node(Root)
            && (index + 1..p.child_count())
                .any(|i| p.child(i).unwrap().1.kind() == Kind::Token(Invalid))
        {
            return None;
        }
        match (p.kind(), child) {
            (Kind::Node(Object), Kind::Node(Member)) => Some(Entry::Property),
            (Kind::Node(Member), Kind::Token(String)) if index == 0 => Some(Entry::Key),
            (
                Kind::Node(Member | Root | Array),
                Kind::Node(Object | Array) | Kind::Token(String | Number | True | False | Null),
            ) => Some(Entry::Value),
            _ => None,
        }
    }
    fn window(self, p: &Node, edit: std::ops::Range<usize>) -> Option<Window<Entry>> {
        let object = match p.kind() {
            Kind::Node(Object) => true,
            Kind::Node(Array) => false,
            _ => return None,
        };
        // Only reuse the siblings outside two untouched separator tokens.
        // Separators in quoted text and nested lists are never direct children.
        let mut left = p.covering(edit.start.checked_sub(1)?)?;
        // A group that isn't closed ends with missing syntax instead.
        let mut right = p.covering(edit.end).unwrap_or(p.child_count() - 1);
        while !matches!(
            p.child(left)?.1.kind(),
            Kind::Token(LBrace | LBracket | Comma)
        ) {
            left = left.checked_sub(1)?;
        }
        while !matches!(
            p.child(right)?.1.kind(),
            Kind::Token(RBrace | RBracket | MissingBrace | MissingBracket | Comma)
        ) {
            right += 1;
        }
        Some(Window {
            children: left + 1..right,
            entry: Entry::Items {
                object,
                allow_empty: left == 0
                    && matches!(p.child(right)?.1.kind(), Kind::Token(RBrace | RBracket)),
            },
        })
    }
}

/// What recovery knows about the text around it.
#[derive(Default)]
struct Recovery {
    /// Open groups that wait for a `}`, and for a `]`.
    braces: usize,
    brackets: usize,
    /// The bracket that closes the document's outermost group.
    last: Option<u16>,
    /// Where the last lookahead past closing brackets ended, and what is there.
    /// A long run of them is then read once, not once for each bracket.
    next: (usize, Option<u16>),
    /// The input ended inside a string or a group, or went too deep. Unless
    /// the document ends too, more text would be read differently.
    cut: bool,
}
impl Recovery {
    fn waiting(&mut self, close: u16) -> &mut usize {
        if close == 125 {
            &mut self.braces
        } else {
            &mut self.brackets
        }
    }
    /// Whether the next closing bracket ends no open group. One that a comma
    /// follows may end a group and still be extra: a `]` in an object, or the
    /// outermost group's own bracket. Its opening bracket is missing further in.
    fn unmatched(&mut self, b: &Input, object: bool) -> bool {
        let Some(c @ (93 | 125)) = b.peek() else {
            return false;
        };
        let waiting = *self.waiting(c);
        if waiting == 0 {
            return true;
        }
        if !(object && c == 93 || waiting == 1 && self.last == Some(c)) {
            return false;
        }
        let at = b.position();
        if self.next.0 <= at {
            let s = b.remaining();
            let next = s
                .iter()
                .position(|c| !matches!(c, 9 | 10 | 13 | 32 | 93 | 125));
            let unit = next.map(|i| s[i]).or(b.after());
            self.next = (at + next.unwrap_or(s.len()), unit);
        }
        // What follows the bracket after this text isn't known here.
        self.cut |= matches!(self.next.1, Some(93 | 125));
        self.next.1 == Some(44)
    }
    fn skip_unmatched(&mut self, b: &mut Input, object: bool) {
        while self.unmatched(b, object) {
            b.issue(Invalid, 1);
            whitespace(b)
        }
    }
}
fn bad_atom(b: &mut Input, r: &mut Recovery) {
    let s = b.remaining();
    if s.is_empty() {
        return;
    }
    let mut n = 1;
    if s[0] == 34 {
        loop {
            let Some(&c) = s.get(n) else {
                r.cut = true;
                break;
            };
            if matches!(c, 10 | 13) {
                break;
            }
            n += 1;
            if c == 34 {
                break;
            }
            if c == 92 && n < s.len() && !matches!(s[n], 10 | 13) {
                n += 1
            }
        }
    } else {
        // Missing opening quote in a bare phrase. A stranded closing
        // quote before a separator would otherwise invert string boundaries
        // through the rest of a minified document.
        let end = s
            .iter()
            .take(4096)
            .position(|c| matches!(c, 10 | 13 | 34 | 44 | 58 | 91 | 92 | 93 | 123 | 125));
        if let Some(i) = end
            && s[i] == 34
            && matches!(s.get(i + 1), None | Some(44 | 58 | 93 | 125))
        {
            b.issue(Invalid, i + 1);
            return;
        }
        while n < s.len() && !matches!(s[n], 9 | 10 | 13 | 32 | 34 | 44 | 58 | 91 | 93 | 123 | 125)
        {
            n += 1
        }
    }
    b.issue(Invalid, n)
}
fn recover_value(b: &mut Input, depth: usize, r: &mut Recovery) {
    match b.peek() {
        Some(123 | 91) if depth < MAX_DEPTH => {
            let object = b.peek() == Some(123);
            let (k, open, close, end, missing) = if object {
                (Object, LBrace, RBrace, 125, MissingBrace)
            } else {
                (Array, LBracket, RBracket, 93, MissingBracket)
            };
            b.start();
            b.token(open, 1);
            *r.waiting(end) += 1;
            recover_list(b, depth + 1, object, true, Some(end), r);
            *r.waiting(end) -= 1;
            if b.peek() == Some(end) {
                b.token(close, 1)
            } else {
                r.cut |= b.peek().is_none();
                b.issue(missing, 0)
            }
            b.finish(k)
        }
        Some(123 | 91) => {
            r.cut = true;
            b.issue(Invalid, b.remaining().len())
        }
        Some(44 | 93 | 125) | None => b.issue(MissingValue, 0),
        _ => {
            if value(b, depth).is_err() {
                bad_atom(b, r)
            }
        }
    }
}
fn recover_list(
    b: &mut Input,
    depth: usize,
    object: bool,
    empty: bool,
    stop: Option<u16>,
    r: &mut Recovery,
) {
    whitespace(b);
    // `[],` has to go on like `[1],`, or typing in it would change more than it.
    if empty && b.peek() == stop && !r.unmatched(b, object) {
        return;
    }
    let mut separated = true;
    loop {
        if matches!(b.peek(), None | Some(44 | 93 | 125)) {
            b.issue(if object { MissingKey } else { MissingValue }, 0)
        } else if object {
            b.start();
            // After a comma, a group more likely follows an object that isn't
            // closed. Its bracket is then a bad key, and its members go on.
            if b.peek() == Some(58) || !separated && matches!(b.peek(), Some(91 | 123)) {
                b.issue(MissingKey, 0)
            } else if string(b).is_err() {
                bad_atom(b, r)
            }
            whitespace(b);
            if b.peek() == Some(58) {
                b.token(Colon, 1)
            } else {
                b.issue(MissingColon, 0)
            }
            whitespace(b);
            recover_value(b, depth, r);
            b.finish(Member)
        } else {
            recover_value(b, depth, r)
        }
        whitespace(b);
        r.skip_unmatched(b, object);
        separated = b.peek() == Some(44);
        match b.peek() {
            None | Some(93 | 125) => return,
            Some(44) => {
                b.token(Comma, 1);
                whitespace(b)
            }
            _ => b.issue(MissingComma, 0),
        }
    }
}
