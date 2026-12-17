//! Lossless recursive JSON grammar. All offsets and token widths use UTF-16.
use textify_syntax::{
    TokenKind,
    nested::{self, Builder, Grammar, Green, Kind, Window},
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
    fn child_depth(self, n: JsonNode, depth: usize) -> usize {
        depth + usize::from(matches!(n, Object | Array))
    }
    fn parse(self, e: Entry, depth: usize, b: &mut Input) -> Parsed {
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
    fn recover(self, e: Entry, depth: usize, b: &mut Input) -> bool {
        match e {
            Entry::Document => {
                b.start();
                whitespace(b);
                recover_value(b, depth);
                whitespace(b);
                if !b.remaining().is_empty() {
                    b.issue(Invalid, b.remaining().len())
                }
                b.finish(Root)
            }
            Entry::Items {
                object,
                allow_empty,
            } if sealed(b.remaining(), depth) => {
                b.start();
                recover_list(b, depth, object, allow_empty, None);
                b.finish(Fragment)
            }
            _ => return false,
        }
        true
    }
    fn restart(self, p: &Node, index: usize) -> Option<Entry> {
        let child = p.child(index)?.1.kind();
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
        let mut right = p.covering(edit.end)?;
        while !matches!(
            p.child(left)?.1.kind(),
            Kind::Token(LBrace | LBracket | Comma)
        ) {
            left = left.checked_sub(1)?;
        }
        while !matches!(
            p.child(right)?.1.kind(),
            Kind::Token(RBrace | RBracket | Comma)
        ) {
            right += 1;
        }
        Some(Window {
            children: left + 1..right,
            entry: Entry::Items {
                object,
                allow_empty: left == 0 && right + 1 == p.child_count(),
            },
        })
    }
}

// A damaged item may be recovered locally only if quotation and group
// boundaries are still isolated from their neighbours.
fn sealed(s: &[u16], depth: usize) -> bool {
    let mut stack = Vec::new();
    let mut quoted = false;
    let mut previous = None;
    let mut escaped = false;
    for &c in s {
        if quoted {
            if c < 32 {
                return false;
            }
            if escaped {
                escaped = false
            } else if c == 92 {
                escaped = true
            } else if c == 34 {
                quoted = false
            }
        } else {
            match c {
                34 => {
                    if !matches!(previous, None | Some(58 | 44 | 91 | 123)) {
                        return false;
                    }
                    quoted = true;
                }
                91 => stack.push(93),
                123 => stack.push(125),
                93 | 125 if stack.pop() != Some(c) => return false,
                _ => (),
            }
        }
        if !matches!(c, 9 | 10 | 13 | 32) {
            previous = Some(c)
        }
        if depth + stack.len() > MAX_DEPTH {
            return false;
        }
    }
    !quoted && stack.is_empty()
}
fn bad_atom(b: &mut Input) {
    let s = b.remaining();
    if s.is_empty() {
        return;
    }
    let mut n = 1;
    if s[0] == 34 {
        while n < s.len() && !matches!(s[n], 10 | 13) {
            let c = s[n];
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
fn recover_value(b: &mut Input, depth: usize) {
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
            recover_list(b, depth + 1, object, true, Some(end));
            if b.peek() == Some(end) {
                b.token(close, 1)
            } else {
                b.issue(missing, 0)
            }
            b.finish(k)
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
fn recover_list(b: &mut Input, depth: usize, object: bool, empty: bool, stop: Option<u16>) {
    whitespace(b);
    if empty && b.peek() == stop {
        return;
    }
    loop {
        if matches!(b.peek(), None | Some(44 | 93 | 125)) {
            b.issue(if object { MissingKey } else { MissingValue }, 0)
        } else if object {
            b.start();
            if b.peek() == Some(58) {
                b.issue(MissingKey, 0)
            } else if string(b).is_err() {
                bad_atom(b)
            }
            whitespace(b);
            if b.peek() == Some(58) {
                b.token(Colon, 1)
            } else {
                b.issue(MissingColon, 0)
            }
            whitespace(b);
            recover_value(b, depth);
            b.finish(Member)
        } else {
            recover_value(b, depth)
        }
        whitespace(b);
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
