//! A third language, using only the public core API.
//! Each nonempty record consists of a key, an equals sign and a value.
use textify_syntax::{
    Document, Kind, Language, Lexer, Parser, Syntax, Token, TokenKind, TokenSink,
};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Part {
    Key,
    Equals,
    Value,
    End,
}
impl TokenKind for Part {
    const ALL: &'static [Self] = &[Self::Key, Self::Equals, Self::Value, Self::End];
    fn id(self) -> u16 {
        self as u16
    }
    fn is_literal(self, _: &[u16]) -> bool {
        matches!(self, Self::Equals | Self::End)
    }
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Record {
    Pair,
    Empty,
    Invalid,
}

#[derive(Copy, Clone)]
struct RecordLexer;
impl Lexer for RecordLexer {
    type Kind = Part;
    type State = ();
    fn lex(self, line: &[u16], _: &mut (), out: &mut TokenSink<Part>) {
        let body = line
            .strip_suffix(&[13, 10])
            .or_else(|| line.strip_suffix(&[10]))
            .unwrap_or(line);
        if let Some(i) = body.iter().position(|&c| c == u16::from(b'=')) {
            out.emit(Part::Key, i);
            out.emit(Part::Equals, 1);
            out.emit(Part::Value, body.len() - i - 1);
        } else {
            out.emit(Part::Key, body.len());
        }
        out.emit(Part::End, line.len() - body.len());
    }
}

#[derive(Copy, Clone)]
struct RecordParser;
impl Parser for RecordParser {
    type Token = Part;
    type Kind = Record;
    type State = ();
    fn parse(self, _: &[u16], tokens: &[Token<Part>], _: &mut ()) -> Syntax<Record> {
        let mut kinds = tokens.iter().map(|t| t.kind);
        let kind = match (kinds.next(), kinds.next()) {
            (Some(Part::Key), Some(Part::Equals)) => Record::Pair,
            (Some(Part::End), _) => Record::Empty,
            _ => Record::Invalid,
        };
        Syntax { kind, level: 0 }
    }
}
#[derive(Copy, Clone)]
struct Records;
impl Language for Records {
    type Token = Part;
    type Syntax = Record;
    type Lexer = RecordLexer;
    type Parser = RecordParser;
    fn lexer(self) -> RecordLexer {
        RecordLexer
    }
    fn parser(self) -> RecordParser {
        RecordParser
    }
}
fn main() {
    let input: Vec<_> = "name=Stan\r\ncity=Singapore\n".encode_utf16().collect();
    let before = Document::new(Records, &input);
    let value = before.red().token_at(5).unwrap();
    assert_eq!(value.green().kind(), Kind::Token(Part::Value));
    let after = before
        .replace(&value, &"Stan Chang".encode_utf16().collect::<Vec<_>>())
        .unwrap();
    assert_eq!((after.lexed, after.rebuilt, after.suffix), (1, 1, 1));
    assert!(
        before
            .red()
            .child(1)
            .unwrap()
            .green()
            .shares(after.red().child(1).unwrap().green())
    );
    println!(
        "Second record moved from {} to {} and kept its green node.",
        before.line(1).unwrap().0,
        after.line(1).unwrap().0
    );
}
