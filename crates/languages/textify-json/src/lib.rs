//! Lossless recursive JSON grammar. All offsets and token widths use UTF-16.
use textify_syntax::{
    TokenKind,
    nested::{self, Builder, Grammar, Green, Kind},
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
    Key,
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
        Key,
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
        !matches!(self, Key | String | Number | Whitespace | Invalid)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JsonNode {
    Root,
    Object,
    Array,
    Member,
    Error,
}
use JsonNode::*;
#[derive(Clone, Copy)]
pub enum Entry {
    Document,
    Value,
    Key,
}
type Input<'a> = Builder<'a, Json>;
type Parsed = Result<(), usize>;

fn blank(c: u16) -> bool {
    matches!(c, 9 | 10 | 13 | 32)
}
fn whitespace(b: &mut Input) {
    let n = b.remaining().iter().take_while(|&&u| blank(u)).count();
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
/// A key or a string value.
fn string(b: &mut Input, kind: JsonToken) -> Parsed {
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
                b.token(kind, i + 1);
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
    b.start(Member);
    string(b, Key)?;
    whitespace(b);
    punct(b, 58, Colon)?;
    whitespace(b);
    value(b, depth)?;
    b.finish();
    Ok(())
}
fn list(b: &mut Input, depth: usize, object: bool, stop: u16) -> Parsed {
    whitespace(b);
    if b.peek() == Some(stop) {
        return Ok(());
    }
    loop {
        if b.reuse() {
        } else if object {
            member(b, depth)?
        } else {
            value(b, depth)?
        }
        whitespace(b);
        if b.peek() == Some(stop) {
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
            b.start(group);
            b.token(open, 1);
            list(b, depth + 1, object, end)?;
            punct(b, end, close)?;
            b.finish();
            Ok(())
        }
        Some(34) => string(b, String),
        Some(45 | 48..=57) => number(b),
        Some(116) => keyword(b, b"true", True),
        Some(102) => keyword(b, b"false", False),
        Some(110) => keyword(b, b"null", Null),
        _ => Err(b.position()),
    }
}
impl Grammar for Json {
    type Token = JsonToken;
    type Node = JsonNode;
    type Entry = Entry;
    const DEPTH: usize = MAX_DEPTH;
    fn root(self) -> Entry {
        Entry::Document
    }
    fn error_kinds(self) -> (JsonNode, JsonToken) {
        (Error, Invalid)
    }
    fn parse(self, e: Entry, b: &mut Input) -> Parsed {
        match e {
            Entry::Document => {
                b.start(Root);
                whitespace(b);
                value(b, 0)?;
                whitespace(b);
                b.finish()
            }
            // Only a value without a group in it can take a token's place.
            Entry::Value => value(b, MAX_DEPTH)?,
            Entry::Key => string(b, Key)?,
        }
        Ok(())
    }
    fn recover(self, b: &mut Input) -> bool {
        let mut r = Lookahead::default();
        b.start(Root);
        whitespace(b);
        recover_value(b, 0, &mut r);
        whitespace(b);
        r.skip_unmatched(b);
        // More text is read as a list without brackets, so it keeps its syntax.
        if b.peek().is_some() {
            b.start(Error);
            if b.peek() == Some(44) {
                b.issue(Invalid, 1);
                whitespace(b)
            } else {
                b.issue(MissingComma, 0)
            }
            recover_list(b, 0, false, None, &mut r);
            b.finish()
        }
        b.finish();
        true
    }
    fn restart(self, p: &Node, index: usize) -> Option<Entry> {
        match (p.kind(), p.child(index)?.1.kind()) {
            (Kind::Node(Member), Kind::Token(Key)) => Some(Entry::Key),
            (
                Kind::Node(Member | Root | Array),
                Kind::Token(String | Number | True | False | Null),
            ) => Some(Entry::Value),
            _ => None,
        }
    }
    // Text after the outermost value is a list without brackets.
    fn alike(a: JsonNode, b: JsonNode) -> bool {
        a == b || matches!((a, b), (Array | Error, Array | Error))
    }
    fn item(self, p: &Node, index: usize) -> bool {
        let kind = |i: usize| p.child(i).unwrap().1.kind();
        let blank = Kind::Token(Whitespace);
        let mut before = (0..index).rev().map(kind);
        match (before.find(|k| *k != blank), p.kind(), kind(index)) {
            (Some(Kind::Token(LBrace | LBracket | Comma)), Kind::Node(list), item) => match item {
                Kind::Node(Member) => list == Object,
                Kind::Node(_) | Kind::Token(String | Number | True | False | Null) => {
                    matches!(list, Array | Error)
                }
                _ => false,
            },
            // Text without a comma after it may go on, but not past a blank and
            // a bracket.
            (Some(Kind::Token(MissingComma)), _, Kind::Node(Object | Array)) => {
                before.next() == Some(blank)
            }
            _ => false,
        }
    }
}

/// Where the last lookahead past closing brackets ended, and the next two units
/// from there that aren't blank. A long run of brackets is then read once, not
/// once for each of them.
#[derive(Default)]
struct Lookahead {
    end: usize,
    next: [Option<u16>; 2],
}
impl Lookahead {
    /// Whether the next closing bracket ends no open group. One that ends the
    /// outermost group, or one further out than the last, may still be extra:
    /// its opening bracket is missing further in. Then what follows doesn't fit
    /// where the brackets lead.
    fn unmatched(&mut self, b: &Input) -> bool {
        let Some(c @ (93 | 125)) = b.peek() else {
            return false;
        };
        let kind = |c| if c == 93 { Array } else { Object };
        let mut open = b.groups().rev().filter(|g| *g != Member);
        let last = open.clone().next();
        let object = last == Some(Object);
        let own = last == Some(kind(c));
        if own && open.clone().nth(1) != Some(Root) {
            return false;
        }
        if !open.clone().any(|g| g == kind(c)) {
            return true;
        }
        let s = b.remaining();
        let at = b.position();
        if self.end <= at {
            let next = s.iter().position(|&c| !blank(c) && !matches!(c, 93 | 125));
            self.end = at + next.unwrap_or(s.len());
            let mut units = s[self.end - at..].iter().copied().filter(|c| !blank(*c));
            self.next = [units.next(), units.next()].map(|unit| unit.or(b.after()))
        }
        let [unit, next] = self.next;
        if unit != Some(44) {
            return !own && unit.is_some();
        }
        if object && c == 93 {
            return true;
        }
        for &c in s[..self.end - at]
            .iter()
            .filter(|c| !blank(**c))
            .take(MAX_DEPTH)
        {
            let mut outer = open.clone();
            if outer.any(|g| g == kind(c)) {
                open = outer
            }
        }
        let group = matches!(next, Some(91 | 123));
        match open.next() {
            Some(Array | Error) => false,
            Some(Object) => group,
            _ => !(object && group),
        }
    }
    fn skip_unmatched(&mut self, b: &mut Input) {
        while self.unmatched(b) {
            b.issue(Invalid, 1);
            whitespace(b)
        }
    }
}
fn bad_atom(b: &mut Input) {
    let s = b.remaining();
    if s.is_empty() {
        return;
    }
    let mut n = 1;
    if s[0] == 34 {
        while let Some(&c) = s.get(n) {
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
        // Punctuation at the end of an open string was likely there first.
        if n < s.len() || b.after().is_none() {
            while matches!(s[n - 1], 9 | 32 | 44 | 93 | 125) {
                n -= 1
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
/// Skip a bracket that what follows shows to be extra. That is the unit right
/// after it, and the first one that isn't blank.
fn skip_bracket(b: &mut Input, extra: fn(u16, u16, u16) -> bool) {
    if let Some((&c @ (91 | 93 | 123 | 125), rest)) = b.remaining().split_first()
        && let Some(next) = rest.first().copied().or(b.after())
        && let Some(unit) = rest.iter().copied().find(|c| !blank(*c)).or(b.after())
        && extra(c, next, unit)
    {
        b.issue(Invalid, 1);
        whitespace(b)
    }
}
/// A closing bracket right before a key or a value.
fn closes_early(c: u16, next: u16, _: u16) -> bool {
    matches!(c, 93 | 125) && !blank(next) && !matches!(next, 44 | 58 | 93 | 125)
}
fn recover_value(b: &mut Input, depth: usize, r: &mut Lookahead) {
    match b.peek() {
        Some(123 | 91) if depth < MAX_DEPTH => {
            let object = b.peek() == Some(123);
            let (k, open, close, end, missing) = if object {
                (Object, LBrace, RBrace, 125, MissingBrace)
            } else {
                (Array, LBracket, RBracket, 93, MissingBracket)
            };
            b.start(k);
            b.token(open, 1);
            recover_list(b, depth + 1, object, Some(end), r);
            if b.peek() == Some(end) {
                b.token(close, 1)
            } else {
                b.issue(missing, 0)
            }
            b.finish()
        }
        Some(123 | 91) => b.issue(Invalid, b.remaining().len()),
        Some(44 | 93 | 125) | None => b.issue(MissingValue, 0),
        _ => {
            if value(b, depth).is_err() {
                bad_atom(b)
            }
        }
    }
}
fn recover_list(b: &mut Input, depth: usize, object: bool, stop: Option<u16>, r: &mut Lookahead) {
    whitespace(b);
    if stop.is_some() && b.peek() == stop {
        return;
    }
    let mut separated = true;
    loop {
        skip_bracket(b, closes_early);
        if (separated || !object) && b.reuse() {
        } else if matches!(b.peek(), None | Some(44 | 93 | 125)) {
            b.issue(if object { MissingKey } else { MissingValue }, 0)
        } else if object {
            b.start(Member);
            // After a comma, a group more likely follows an object that isn't
            // closed. Its bracket is then a bad key, and its members go on.
            if b.peek() == Some(58) || !separated && matches!(b.peek(), Some(91 | 123)) {
                b.issue(MissingKey, 0)
            } else if string(b, Key).is_err() {
                bad_atom(b)
            }
            whitespace(b);
            skip_bracket(b, |_, _, unit| unit == 58);
            if b.peek() == Some(58) {
                b.token(Colon, 1)
            } else {
                b.issue(MissingColon, 0)
            }
            whitespace(b);
            skip_bracket(b, closes_early);
            recover_value(b, depth, r);
            b.finish()
        } else {
            recover_value(b, depth, r)
        }
        // After a blank, this could be the start of the next record.
        skip_bracket(b, |c, _, unit| matches!(c, 91 | 123) && unit == 44);
        let rest = b.remaining();
        whitespace(b);
        r.skip_unmatched(b);
        let gap = &rest[..rest.len() - b.remaining().len()];
        separated = b.peek() == Some(44);
        match b.peek() {
            // The next group was left out.
            None if !object && !gap.is_empty() && matches!(b.after(), Some(91 | 123)) => {
                b.issue(MissingComma, 0)
            }
            None | Some(93 | 125) => return,
            // A group that starts a line is the next record. This one isn't closed.
            Some(91 | 123) if object && gap.contains(&10) => return,
            Some(44) => {
                b.token(Comma, 1);
                whitespace(b)
            }
            _ => b.issue(MissingComma, 0),
        }
    }
}
