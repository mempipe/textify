//! Error regions in a grammar whose windows are wider than they need to be.
//! A list of items that each end with `;`. An item is letters. An empty one is
//! missing, and anything else is an error. A window ends where the next item
//! starts, so a missing item can sit right on its end.
use std::ops::Range;
use textify_syntax::{
    TokenKind,
    nested::{Builder, Document, Grammar, Green, Kind, Mode, Window},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token {
    Word,
    Semicolon,
    Missing,
    Bad,
}
impl TokenKind for Token {
    const ALL: &'static [Self] = &[Self::Word, Self::Semicolon, Self::Missing, Self::Bad];
    fn id(self) -> u16 {
        self as u16
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct List;
impl Grammar for List {
    type Token = Token;
    type Node = List;
    type Entry = ();
    fn root(self) {}
    fn error_kinds(self) -> (List, Token) {
        (List, Token::Bad)
    }
    fn parse(self, _: (), _: usize, b: &mut Builder<'_, Self>) -> Result<(), usize> {
        items(b, true)
    }
    fn recover(self, _: (), _: usize, b: &mut Builder<'_, Self>) -> bool {
        items(b, false).is_ok()
    }
    /// The items the edit touches, and one more on the right. An empty range
    /// takes one more on the left too, so it can reach past the last edit.
    fn window(self, list: &Green<Self>, edit: Range<usize>) -> Option<Window<()>> {
        let end = list.child_count();
        let separators: Vec<_> = (0..end)
            .filter(|&i| list.child(i).unwrap().1.kind() == Kind::Token(Token::Semicolon))
            .collect();
        let at = |i: usize| list.child(i).unwrap().0;
        let before = separators.iter().filter(|&&i| at(i) < edit.start);
        let after = separators.iter().filter(|&&i| at(i) >= edit.end);
        let extra = usize::from(edit.is_empty());
        let left = before.rev().nth(extra).map_or(0, |i| i + 1);
        let right = after.copied().nth(1).map_or(end, |i| i + 1);
        (left > 0 || right < end).then_some(Window {
            children: left..right,
            entry: (),
        })
    }
}
fn items(b: &mut Builder<'_, List>, strict: bool) -> Result<(), usize> {
    b.start();
    while !b.remaining().is_empty() {
        let s = b.remaining();
        let width = s.iter().position(|&c| c == 59).unwrap_or(s.len());
        let word = s[..width].iter().all(|c| matches!(c, 97..=122));
        match (width, word) {
            (0, _) | (_, false) if strict => return Err(b.position()),
            (0, _) => b.issue(Token::Missing, 0),
            (_, false) => b.issue(Token::Bad, width),
            _ => b.token(Token::Word, width),
        }
        match b.peek() {
            Some(_) => b.token(Token::Semicolon, 1),
            None if strict => return Err(b.position()),
            None => b.issue(Token::Missing, 0),
        }
    }
    b.finish(List);
    Ok(())
}

fn leaves(d: &Document<List>) -> Vec<(Kind<Token, List>, usize)> {
    let root = d.green();
    (0..root.child_count())
        .map(|i| root.child(i).unwrap().1)
        .map(|g| (g.kind(), g.width()))
        .collect()
}
#[test]
fn wide_windows_keep_every_error() {
    let mut local = 0;
    for text in ["a;b;?;c;d;e;;f;g;h", ";a;b;c;;d;e;f;!", "a;;;b;c;d;e;?;?"] {
        let text: Vec<u16> = text.encode_utf16().collect();
        let opened = Document::new(List, &text);
        for i in 0..=text.len() {
            for j in i..=text.len().min(i + 4) {
                for insert in ["", "x", ";", "?", ";;", "y;?"] {
                    let insert: Vec<u16> = insert.encode_utf16().collect();
                    let mut next = text.clone();
                    next.splice(i..j, insert.iter().copied());
                    let edited = opened.edit(i..j, &insert).unwrap();
                    // A second edit relies on the regions the first one left.
                    for k in 0..next.len() {
                        let mut last = next.clone();
                        last[k] = 122;
                        let again = edited.edit(k..k + 1, &[122]).unwrap();
                        for (d, text) in [(&edited, &next), (&again, &last)] {
                            let fresh = Document::new(List, text);
                            assert_eq!(d.green().source(), *text);
                            assert_eq!(leaves(d), leaves(&fresh));
                            assert_eq!(d.diagnostics(), fresh.diagnostics());
                        }
                        local += usize::from(again.work().mode != Mode::Full);
                    }
                }
            }
        }
    }
    assert!(local > 1000, "only {local} edits were local");
}
