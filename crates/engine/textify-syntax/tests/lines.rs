//! A line language whose parser state can change while its lexer state stays
//! the same. A `!` line switches every line below it between `Plain` and
//! `Marked`, and the lexer doesn't know.
use std::sync::Arc;
use textify_syntax::{Document, Language, Lexer, Parser, Syntax, Token, TokenKind, TokenSink};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Text,
    End,
}
impl TokenKind for Part {
    const ALL: &'static [Self] = &[Self::Text, Self::End];
    fn id(self) -> u16 {
        self as u16
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Plain,
    Marked,
    Switch,
}

#[derive(Clone, Copy)]
struct Switches;
impl Lexer for Switches {
    type Kind = Part;
    type State = ();
    fn lex(self, line: &[u16], _: &mut (), out: &mut TokenSink<Part>) {
        let end = usize::from(line.last() == Some(&10));
        out.emit(Part::Text, line.len() - end);
        out.emit(Part::End, end)
    }
}
impl Parser for Switches {
    type Token = Part;
    type Kind = Line;
    type State = bool;
    fn parse(self, line: &[u16], _: &[Token<Part>], marked: &mut bool) -> Syntax<Line> {
        let kind = if line.strip_suffix(&[10]).unwrap_or(line) == [33] {
            *marked = !*marked;
            Line::Switch
        } else if *marked {
            Line::Marked
        } else {
            Line::Plain
        };
        Syntax { kind, level: 0 }
    }
}
impl Language for Switches {
    type Token = Part;
    type Syntax = Line;
    type Lexer = Switches;
    type Parser = Switches;
    fn lexer(self) -> Switches {
        self
    }
    fn parser(self) -> Switches {
        self
    }
}

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn a_parser_change_keeps_the_tokens_below() {
    let text = u("a\nbb\nccc\n");
    let d = Document::new(Switches, &text);
    let marked = d.edit(0..0, &u("!\n")).unwrap();
    // Only the new line is lexed. The three below it are parsed again.
    assert_eq!((marked.lexed, marked.rebuilt), (1, 4));
    for i in 0..3 {
        let (old, new) = (d.line(i).unwrap().1, marked.line(i + 1).unwrap().1);
        assert!(Arc::ptr_eq(&old.tokens, &new.tokens));
        assert_eq!(new.syntax.kind, Line::Marked);
    }
    let fresh = Document::new(Switches, &u("!\na\nbb\nccc\n"));
    for i in 0..4 {
        let (a, b) = (marked.line(i).unwrap().1, fresh.line(i).unwrap().1);
        assert_eq!(
            (a.syntax, a.before(), a.after()),
            (b.syntax, b.before(), b.after())
        );
    }
}
