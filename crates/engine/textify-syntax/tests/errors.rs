//! Errors in a line language of fields. A field is `key=value`, both in lower
//! case letters. A line holding only `"` opens or closes a quote, and every
//! line inside a quote is a value, so the same text can be wrong outside a
//! quote and right inside one.
use std::sync::Arc;
use textify_syntax::{
    Diagnostic, Document, Green, Kind, Language, Lexer, Parser, Syntax, Token, TokenKind, TokenSink,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Key,
    Equals,
    Value,
    Quote,
    End,
    MissingEquals,
    MissingValue,
    Junk,
}
use Part::*;
impl TokenKind for Part {
    const ALL: &'static [Self] = &[
        Key,
        Equals,
        Value,
        Quote,
        End,
        MissingEquals,
        MissingValue,
        Junk,
    ];
    fn id(self) -> u16 {
        self as u16
    }
    fn is_literal(self, _: &[u16]) -> bool {
        true
    }
    fn is_error(self) -> bool {
        matches!(self, MissingEquals | MissingValue | Junk)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Field,
    Text,
    Other,
}

fn letters(s: &[u16]) -> usize {
    s.iter().take_while(|c| matches!(c, 97..=122)).count()
}

#[derive(Clone, Copy)]
struct Fields;
impl Lexer for Fields {
    type Kind = Part;
    type State = bool;
    fn lex(self, line: &[u16], quoted: &mut bool, out: &mut TokenSink<Part>) {
        let end = usize::from(line.last() == Some(&10));
        let body = &line[..line.len() - end];
        if body == [34] {
            *quoted = !*quoted;
            out.emit(Quote, 1);
        } else if *quoted {
            out.emit(Value, body.len());
        } else if !body.is_empty() {
            let key = letters(body);
            let rest = &body[key..];
            out.emit(Key, key);
            if key == 0 {
                out.emit(Junk, body.len());
            } else if rest.is_empty() {
                out.missing(MissingEquals);
                out.missing(MissingValue);
            } else if rest[0] == 61 {
                out.emit(Equals, 1);
                let value = letters(&rest[1..]);
                if value == 0 {
                    out.missing(MissingValue)
                }
                out.emit(Value, value);
                out.emit(Junk, rest.len() - 1 - value);
            } else {
                out.emit(Junk, rest.len());
            }
        }
        out.emit(End, end)
    }
}
impl Parser for Fields {
    type Token = Part;
    type Kind = Line;
    type State = ();
    fn parse(self, _: &[u16], tokens: &[Token<Part>], _: &mut ()) -> Syntax<Line> {
        let kind = match tokens.first().map(|t| t.kind) {
            Some(Key) => Line::Field,
            Some(Value | Quote) => Line::Text,
            _ => Line::Other,
        };
        Syntax { kind, level: 0 }
    }
}
impl Language for Fields {
    type Token = Part;
    type Syntax = Line;
    type Lexer = Fields;
    type Parser = Fields;
    fn lexer(self) -> Fields {
        self
    }
    fn parser(self) -> Fields {
        self
    }
}

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn tokens(d: &Document<Fields>, line: usize) -> Vec<(Part, usize)> {
    let row = d.line(line).unwrap().1;
    row.tokens.iter().map(|t| (t.kind, t.width)).collect()
}
fn error(kind: Part, range: std::ops::Range<usize>) -> Diagnostic<Part> {
    Diagnostic { kind, range }
}
fn source(g: &Green<Fields>, out: &mut Vec<u16>) {
    match g.text() {
        Some(text) if g.is_token() => out.extend_from_slice(text),
        _ => (0..g.child_count()).for_each(|i| source(&g.child(i).unwrap().1, out)),
    }
}

#[test]
fn a_missing_part_keeps_the_line() {
    let text = u("ab=\n");
    let d = Document::new(Fields, &text);
    assert_eq!(d.line(0).unwrap().1.syntax.kind, Line::Field);
    assert_eq!(
        tokens(&d, 0),
        [(Key, 2), (Equals, 1), (MissingValue, 0), (End, 1)]
    );
    assert_eq!(d.diagnostics(), [error(MissingValue, 3..3)]);
    let mut rebuilt = vec![];
    source(d.green(), &mut rebuilt);
    assert_eq!(rebuilt, text);
    // A position finds the unit there, never the missing token before it.
    assert_eq!(
        d.red().token_at(3).unwrap().green().kind(),
        Kind::Token(End)
    );
}
#[test]
fn missing_parts_can_follow_each_other() {
    let d = Document::new(Fields, &u("ab\n"));
    assert_eq!(
        tokens(&d, 0),
        [(Key, 2), (MissingEquals, 0), (MissingValue, 0), (End, 1)]
    );
    assert_eq!(
        d.diagnostics(),
        [error(MissingEquals, 2..2), error(MissingValue, 2..2)]
    );
}
#[test]
fn unexpected_text_keeps_its_source() {
    let d = Document::new(Fields, &u("a=b c\n1\n"));
    assert_eq!(
        tokens(&d, 0),
        [(Key, 1), (Equals, 1), (Value, 1), (Junk, 2), (End, 1)]
    );
    assert_eq!(tokens(&d, 1), [(Junk, 1), (End, 1)]);
    assert_eq!(d.diagnostics(), [error(Junk, 3..5), error(Junk, 6..7)]);
}
#[test]
fn a_valid_document_reports_nothing() {
    let d = Document::new(Fields, &u("a=b\n\"\n1 2\n\"\nc=d"));
    assert_eq!(d.diagnostics(), []);
}
#[test]
fn an_error_moves_with_its_line() {
    let d = Document::new(Fields, &u("a=\nb=c\n"));
    let next = d.edit(0..0, &u("x=y\n")).unwrap();
    assert_eq!(next.diagnostics(), [error(MissingValue, 6..6)]);
    // The line keeps its tokens, and with them its error.
    assert_eq!((next.lexed, next.rebuilt), (1, 1));
    let (old, new) = (d.line(0).unwrap().1, next.line(1).unwrap().1);
    assert!(Arc::ptr_eq(old, new));
}
#[test]
#[should_panic(expected = "zero-width tokens in a row")]
fn a_lexer_that_never_advances_is_stopped() {
    #[derive(Clone, Copy)]
    struct Stuck;
    impl Lexer for Stuck {
        type Kind = Part;
        type State = ();
        fn lex(self, line: &[u16], _: &mut (), out: &mut TokenSink<Part>) {
            // Waits for a value that never comes.
            while letters(line) == 0 {
                out.missing(MissingValue)
            }
            out.emit(Value, line.len())
        }
    }
    impl Language for Stuck {
        type Token = Part;
        type Syntax = Line;
        type Lexer = Stuck;
        type Parser = Fields;
        fn lexer(self) -> Stuck {
            self
        }
        fn parser(self) -> Fields {
            Fields
        }
    }
    Document::new(Stuck, &u("1"));
}
#[test]
#[should_panic(expected = "only an error can take no width")]
fn a_missing_token_is_an_error() {
    #[derive(Clone, Copy)]
    struct Empty;
    impl Lexer for Empty {
        type Kind = Part;
        type State = ();
        fn lex(self, line: &[u16], _: &mut (), out: &mut TokenSink<Part>) {
            out.missing(Key);
            out.emit(Value, line.len())
        }
    }
    impl Language for Empty {
        type Token = Part;
        type Syntax = Line;
        type Lexer = Empty;
        type Parser = Fields;
        fn lexer(self) -> Empty {
            self
        }
        fn parser(self) -> Fields {
            Fields
        }
    }
    Document::new(Empty, &u("a"));
}

fn same_tree(a: &Green<Fields>, b: &Green<Fields>) {
    assert_eq!((a.kind(), a.width()), (b.kind(), b.width()));
    assert_eq!(a.text(), b.text());
    assert_eq!(a.child_count(), b.child_count());
    for i in 0..a.child_count() {
        let ((p, x), (q, y)) = (a.child(i).unwrap(), b.child(i).unwrap());
        assert_eq!(p, q);
        same_tree(&x, &y)
    }
}
fn verify(d: &Document<Fields>, text: &[u16]) {
    let fresh = Document::new(Fields, text);
    assert_eq!(d.line_count(), fresh.line_count());
    for i in 0..d.line_count() {
        let ((p, x), (q, y)) = (d.line(i).unwrap(), fresh.line(i).unwrap());
        assert_eq!(p, q);
        assert_eq!(x.source[..], y.source[..]);
        assert_eq!(x.tokens, y.tokens);
        assert_eq!(x.syntax, y.syntax);
        assert_eq!((x.before(), x.after()), (y.before(), y.after()));
    }
    assert_eq!(d.diagnostics(), fresh.diagnostics());
    same_tree(d.green(), fresh.green());
    let mut rebuilt = vec![];
    source(d.green(), &mut rebuilt);
    assert_eq!(rebuilt, text);
}
/// Pieces that complete a field, break one, or move a quote.
const PIECES: &[&str] = &["=", "a", "b=", "=c", " ", "1", "\n", "\"", "\"\n", "\n\"\n"];

#[test]
fn edits_that_break_and_repair_match_a_fresh_parse() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut random = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below.max(1) as u64) as usize
    };
    for source in [
        "a=b\nc=d\ne=f\n",
        "a=\n\"\nx y\n\"\nb\n",
        "a=b c\n1\n\"\nq=\n",
    ] {
        for _ in 0..40 {
            let mut text = u(source);
            let mut d = Document::new(Fields, &text);
            for _ in 0..120 {
                let from = random(text.len() + 1);
                let width = if random(3) == 0 { random(4) } else { 0 };
                let to = (from + width).min(text.len());
                let insert = match random(3) {
                    0 => vec![],
                    _ => u(PIECES[random(PIECES.len())]),
                };
                d = d.edit(from..to, &insert).unwrap();
                text.splice(from..to, insert);
                verify(&d, &text);
            }
        }
    }
}
