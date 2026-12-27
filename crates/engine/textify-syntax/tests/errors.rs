//! Errors in a line language of fields. A field is `key=value`, both in lower
//! case letters. A line holding only `"` opens or closes a quote, and every
//! line inside a quote is a value, so the same text can be wrong outside a
//! quote and right inside one.
use std::sync::Arc;
use textify_syntax::{
    Diagnostic, Document, Green, Kind, Language, Lexer, Syntax, Token, TokenKind, TokenSink,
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
    MissingQuote,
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
        MissingQuote,
        Junk,
    ];
    fn id(self) -> u16 {
        self as u16
    }
    fn is_literal(self, _: &[u16]) -> bool {
        true
    }
    fn is_error(self) -> bool {
        matches!(self, MissingEquals | MissingValue | MissingQuote | Junk)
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
    fn end(self, &quoted: &bool) -> Option<Part> {
        quoted.then_some(MissingQuote)
    }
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
impl Language for Fields {
    type Token = Part;
    type Syntax = Line;
    type Lexer = Fields;
    fn lexer(self) -> Fields {
        self
    }
    fn parse(self, _: &[u16], tokens: &[Token<Part>]) -> Syntax<Line> {
        let kind = match tokens.first().map(|t| t.kind) {
            Some(Key) => Line::Field,
            Some(Value | Quote) => Line::Text,
            _ => Line::Other,
        };
        Syntax { kind, level: 0 }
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
    assert_eq!(next.rebuilt, 1);
    let (old, new) = (d.line(0).unwrap().1, next.line(1).unwrap().1);
    assert!(Arc::ptr_eq(old, new));
}
#[test]
fn an_empty_document_ends_in_its_first_state() {
    /// The text needs a line.
    #[derive(Clone, Copy)]
    struct Needy;
    impl Lexer for Needy {
        type Kind = Part;
        type State = bool;
        fn start(self, first: &[u16], _: bool) -> bool {
            first.is_empty()
        }
        fn lex(self, line: &[u16], _: &mut bool, out: &mut TokenSink<Part>) {
            out.emit(Value, line.len())
        }
        fn end(self, &empty: &bool) -> Option<Part> {
            empty.then_some(MissingValue)
        }
    }
    impl Language for Needy {
        type Token = Part;
        type Syntax = Line;
        type Lexer = Needy;
        fn lexer(self) -> Needy {
            self
        }
        fn parse(self, line: &[u16], tokens: &[Token<Part>]) -> Syntax<Line> {
            Fields.parse(line, tokens)
        }
    }
    let empty = Document::new(Needy, &[]);
    assert_eq!(empty.diagnostics(), [error(MissingValue, 0..0)]);
    let full = empty.edit(0..0, &u("a")).unwrap();
    assert_eq!(full.diagnostics(), []);
    assert_eq!(
        full.edit(0..1, &[]).unwrap().diagnostics(),
        empty.diagnostics()
    );
}
#[test]
fn an_edit_asks_only_about_the_lines_it_touches() {
    thread_local!(static ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
    #[derive(Clone, Copy)]
    struct Marked;
    impl Lexer for Marked {
        type Kind = Part;
        type State = bool;
        fn marks(self, line: &[u16]) -> bool {
            ASKED.set(ASKED.get() + 1);
            line == [97, 10]
        }
        fn start(self, _: &[u16], marked: bool) -> bool {
            marked
        }
        fn lex(self, line: &[u16], _: &mut bool, out: &mut TokenSink<Part>) {
            out.emit(Value, line.len())
        }
        fn end(self, &marked: &bool) -> Option<Part> {
            marked.then_some(MissingValue)
        }
    }
    impl Language for Marked {
        type Token = Part;
        type Syntax = Line;
        type Lexer = Marked;
        fn lexer(self) -> Marked {
            self
        }
        fn parse(self, line: &[u16], tokens: &[Token<Part>]) -> Syntax<Line> {
            Fields.parse(line, tokens)
        }
    }
    let mut d = Document::new(Marked, &u(&"b\n".repeat(2000)));
    for (range, insert, marked) in [
        (2000..4000, "", false),
        (1000..1001, "a", true),
        (1200..1200, "a\n", true),
        (1000..1001, "", true),
        (1199..1201, "", false),
        (0..1, "a", false),
        (0..0, "b\n", true),
    ] {
        ASKED.set(0);
        d = d.edit(range, &u(insert)).unwrap();
        assert!(ASKED.get() <= 5, "{}", ASKED.get());
        assert_eq!(!d.diagnostics().is_empty(), marked, "{insert:?}")
    }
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
        fn lexer(self) -> Stuck {
            self
        }
        fn parse(self, line: &[u16], tokens: &[Token<Part>]) -> Syntax<Line> {
            Fields.parse(line, tokens)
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
        fn lexer(self) -> Empty {
            self
        }
        fn parse(self, line: &[u16], tokens: &[Token<Part>]) -> Syntax<Line> {
            Fields.parse(line, tokens)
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
/// A range query finds what filtering the whole document finds. The ranges
/// start and end at every `step`.
fn verify_ranges(d: &Document<Fields>, step: usize) {
    let mut all = vec![];
    let mut pos = 0;
    for i in 0..d.line_count() {
        for (kind, width) in tokens(d, i) {
            all.push(error(kind, pos..pos + width));
            pos += width
        }
    }
    all.extend(d.diagnostics().into_iter().filter(|e| {
        // The error at the end of the input has no token in a line.
        e.kind == MissingQuote
    }));
    for from in (0..=pos).step_by(step) {
        for to in (from..=pos).step_by(step) {
            let mut expected = all.clone();
            expected.retain(|t| match t.range.len() {
                0 => (from..=to).contains(&t.range.start),
                _ => t.range.start < to && from < t.range.end,
            });
            let mut found = vec![];
            let visited = d.visit_tokens(from..to, &mut |kind, at| found.push(error(kind, at)));
            assert_eq!((visited, &found), (Some(()), &expected), "{from}..{to}");
            expected.retain(|t| t.kind.is_error());
            assert_eq!(d.diagnostics_in(from..to), Some(expected), "{from}..{to}");
        }
    }
}
#[test]
fn a_range_finds_the_missing_syntax_at_its_ends() {
    let d = Document::new(Fields, &u("a=\nbc\n\"\nx"));
    verify_ranges(&d, 1);
    verify_ranges(&Document::new(Fields, &[]), 1);
    assert_eq!(
        d.diagnostics_in(2..2),
        Some(vec![error(MissingValue, 2..2)])
    );
    // The end-of-input error counts as missing syntax at the end.
    assert_eq!(
        d.diagnostics_in(9..9),
        Some(vec![error(MissingQuote, 9..9)])
    );
    assert_eq!(d.diagnostics_in(3..4), Some(vec![]));
    let reversed = std::ops::Range { start: 2, end: 1 };
    for outside in [reversed, 0..10] {
        assert_eq!(d.diagnostics_in(outside.clone()), None);
        assert_eq!(d.visit_tokens(outside, &mut |_, _| unreachable!()), None);
    }
}
fn verify(d: &Document<Fields>, text: &[u16]) {
    verify_ranges(d, text.len() / 8 + 1);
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

#[test]
fn closing_and_reopening_at_eof_shares_the_previous_line() {
    let open = Document::new(Fields, &u("a=\n\"\n"));
    let errors = [error(MissingValue, 2..2), error(MissingQuote, 5..5)];
    assert_eq!(open.diagnostics(), errors);
    let closed = open.edit(5..5, &u("\"")).unwrap();
    verify(&closed, &u("a=\n\"\n\""));
    assert_eq!(closed.diagnostics(), &errors[..1]);
    let again = closed.edit(5..6, &[]).unwrap();
    verify(&again, &u("a=\n\"\n"));
    assert!(Arc::ptr_eq(
        open.line(1).unwrap().1,
        again.line(1).unwrap().1
    ));
    assert_eq!(again.diagnostics(), errors);
    assert_eq!(open.diagnostics(), errors);
}
