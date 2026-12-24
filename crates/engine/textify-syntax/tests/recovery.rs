//! Errors in a grammar of statements. Each one is a word and a `;`, in its own
//! group. A capital starts a new word. No separator stands between two
//! statements, so a missing word at the start of one sits exactly where the one
//! before it ends, and a missing `;` sits where the next one starts. A bad word
//! leaves an error on either side of its `;`. A quote makes a word bad, and it
//! goes on to the next quote.
use std::{cell::Cell, ops::Range};
use textify_syntax::{
    TokenKind,
    nested::{Builder, Document, Grammar, Green, Kind, Mode},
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
    fn is_error(self) -> bool {
        matches!(self, Self::Missing | Self::Bad)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Node {
    Program,
    Statement,
}
#[derive(Clone, Copy)]
struct Program;
impl Grammar for Program {
    type Token = Token;
    type Node = Node;
    type Entry = ();
    const DEPTH: usize = usize::MAX;
    fn root(self) {}
    fn error_kinds(self) -> (Node, Token) {
        (Node::Program, Token::Bad)
    }
    fn parse(self, _: (), b: &mut Builder<'_, Self>) -> Result<(), usize> {
        statements(b, true)
    }
    fn recover(self, b: &mut Builder<'_, Self>) -> bool {
        statements(b, false).is_ok()
    }
    /// A statement after a `;`. Without one, the statement before it may have
    /// ended only because this one starts with a capital.
    fn item(self, program: &Green<Self>, i: usize) -> bool {
        ASKED.set(ASKED.get() + 1);
        i == 0 || {
            let before = program.child(i - 1).unwrap().1;
            let mut tokens = (0..before.child_count()).map(|i| before.child(i).unwrap().1);
            tokens.any(|t| t.kind() == Kind::Token(Token::Semicolon))
        }
    }
}
thread_local! {
    /// How many children the engine has looked at.
    static ASKED: Cell<usize> = const { Cell::new(0) };
}
fn statements(b: &mut Builder<'_, Program>, strict: bool) -> Result<(), usize> {
    b.start(Node::Program);
    loop {
        if b.reuse() {
            continue;
        }
        let s = b.remaining();
        if s.is_empty() {
            break;
        }
        b.start(Node::Statement);
        let mut quoted = false;
        let ends = |&i: &usize| {
            quoted ^= s[i] == 39;
            !quoted && (s[i] == 59 || i > 0 && matches!(s[i], 65..=90))
        };
        let width = (0..s.len()).find(ends).unwrap_or(s.len());
        let word = s[..width].iter().all(|c| matches!(c, 65..=90 | 97..=122));
        match (width, word) {
            (0, _) | (_, false) if strict => return Err(b.position()),
            (0, _) => b.issue(Token::Missing, 0),
            (_, false) => b.issue(Token::Bad, width),
            _ => b.token(Token::Word, width),
        }
        match b.peek() {
            Some(59) => {
                b.token(Token::Semicolon, 1);
                if !word {
                    b.issue(Token::Missing, 0)
                }
            }
            // The statement goes on in text that was left out.
            None if b.after().is_some() => return Err(b.position()),
            _ if strict => return Err(b.position()),
            _ => b.issue(Token::Missing, 0),
        }
        b.finish();
    }
    b.finish();
    Ok(())
}

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn leaves(g: &Green<Program>, out: &mut Vec<(Kind<Token, Node>, usize)>) {
    out.push((g.kind(), g.width()));
    for i in 0..g.child_count() {
        leaves(g.child(i).unwrap().1, out)
    }
}
/// A range query finds what filtering the whole document finds. The ranges
/// start and end at every `step`.
fn verify_ranges(d: &Document<Program>, step: usize) {
    let mut elements = Vec::new();
    leaves(d.green(), &mut elements);
    let mut pos = 0;
    let mut all = Vec::new();
    for (kind, width) in elements {
        if let Kind::Token(kind) = kind {
            all.push((kind, pos..pos + width));
            pos += width
        }
    }
    for from in (0..=pos).step_by(step) {
        for to in (from..=pos).step_by(step) {
            let within = |r: &Range<usize>| match r.len() {
                0 => (from..=to).contains(&r.start),
                _ => r.start < to && from < r.end,
            };
            let mut found = Vec::new();
            d.visit_tokens(from..to, &mut |kind, at| found.push((kind, at)));
            let expected: Vec<_> = all.iter().filter(|t| within(&t.1)).cloned().collect();
            assert_eq!(found, expected, "{from}..{to}");
            let mut listed = d.diagnostics().to_vec();
            listed.retain(|e| within(&e.range));
            assert_eq!(d.diagnostics_in(from..to), Some(listed), "{from}..{to}");
        }
    }
    assert_eq!(d.diagnostics_in(0..pos + 1), None);
    assert_eq!(d.visit_tokens(0..pos + 1, &mut |_, _| unreachable!()), None);
}
fn verify(d: &Document<Program>, text: &[u16]) {
    verify_ranges(d, text.len() / 8 + 1);
    let fresh = Document::new(Program, text);
    let (mut found, mut expected) = (Vec::new(), Vec::new());
    leaves(d.green(), &mut found);
    leaves(fresh.green(), &mut expected);
    assert_eq!(d.green().source(), *text);
    assert_eq!(found, expected);
    assert_eq!(d.diagnostics(), fresh.diagnostics());
}

#[test]
fn a_range_finds_the_missing_syntax_at_its_ends() {
    for text in ["", "a;b;?;c;d;e;;f;g;h", ";a;b;c;;d;e;f;!", "a;bCd;E;fG"] {
        verify_ranges(&Document::new(Program, &u(text)), 1);
    }
}
#[test]
fn a_neighbor_keeps_its_error() {
    // The error is after the edited statement, then before it.
    for (text, at, next) in [("a;;b;", 0, "c;;b;"), ("aBd;e;", 2, "aBc;e;")] {
        let opened = Document::new(Program, &u(text));
        let edited = opened.edit(at..at + 1, &u("c")).unwrap();
        verify(&edited, &u(next));
        assert_eq!(edited.diagnostics().len(), 1);
    }
}
#[test]
fn every_small_edit() {
    let mut local = 0;
    for text in [
        "a;b;?;c;d;e;;f;g;h",
        ";a;b;c;;d;e;f;!",
        "a;;;b;c;d;e;?;?;",
        "a;bCd;E;fG",
    ] {
        // Short text is parsed whole, so there has to be some around it.
        let around = "k;".repeat(20);
        let from = around.len();
        let to = from + text.len();
        let text = u(&format!("{around}{text};{around}"));
        let opened = Document::new(Program, &text);
        for i in from..=to {
            for j in i..=to.min(i + 4) {
                for insert in ["", "x", "X", ";", "?", ";;", "y;?", "'"] {
                    let insert = u(insert);
                    let mut next = text.clone();
                    next.splice(i..j, insert.iter().copied());
                    let edited = opened.edit(i..j, &insert).unwrap();
                    verify(&edited, &next);
                    // A second edit relies on the errors the first one kept.
                    for k in from - 2..to {
                        let again = edited.edit(k..k + 1, &[122]).unwrap();
                        let mut last = next.clone();
                        last[k] = 122;
                        verify(&again, &last);
                        local += usize::from(again.work().mode != Mode::Full);
                    }
                }
            }
        }
    }
    assert!(local > 1000, "only {local} edits were local");
}
#[test]
fn a_statement_goes_on_in_the_next() {
    for n in [100, 10_000] {
        let text = u(&format!("a;{}", "b;".repeat(n)));
        let d = Document::new(Program, &text);
        // Without its `;`, the first word goes on in the next statement.
        let next = d.edit(1..2, &[]).unwrap();
        verify(&next, &[&text[..1], &text[2..]].concat());
        assert_eq!(next.work().mode, Mode::Siblings);
        assert!(next.work().submitted < 16);
    }
}
/// Without a `;` nothing is an item. Finding that out must cost little.
#[test]
fn a_long_list_without_items() {
    let d = Document::new(Program, &u(&"Ab".repeat(50_000)));
    ASKED.set(0);
    let next = d.edit(50_001..50_002, &u("c")).unwrap();
    assert_eq!(next.work().mode, Mode::Full);
    assert!(ASKED.get() < 100_000 / 16);
    // The quote goes on in what was left out, and the next item is far away.
    let d = Document::new(Program, &u(&format!("a;b;{};c;", "Ab".repeat(50_000))));
    ASKED.set(0);
    let next = d.edit(0..0, &u("'")).unwrap();
    assert_eq!(next.work().mode, Mode::Full);
    assert!(ASKED.get() < 100_000 / 8);
}
/// The same, where the text between two items has no errors.
#[test]
fn an_error_far_from_the_last_item() {
    #[derive(Clone, Copy)]
    struct Units;
    impl Grammar for Units {
        type Token = Token;
        type Node = Node;
        type Entry = ();
        const DEPTH: usize = usize::MAX;
        fn root(self) {}
        fn error_kinds(self) -> (Node, Token) {
            (Node::Program, Token::Bad)
        }
        fn parse(self, _: (), b: &mut Builder<'_, Self>) -> Result<(), usize> {
            Err(b.position())
        }
        fn recover(self, b: &mut Builder<'_, Self>) -> bool {
            b.start(Node::Program);
            while b.reuse() || b.peek().is_some() {
                match b.peek() {
                    // A quote takes in all that follows.
                    Some(39) if b.after().is_some() => return false,
                    Some(39) => b.issue(Token::Bad, b.remaining().len()),
                    Some(63) => b.issue(Token::Bad, 1),
                    Some(59) => b.token(Token::Semicolon, 1),
                    Some(_) => b.token(Token::Word, 1),
                    None => {}
                }
            }
            b.finish();
            true
        }
        fn item(self, units: &Green<Self>, i: usize) -> bool {
            ASKED.set(ASKED.get() + 1);
            i == 0 || units.child(i - 1).unwrap().1.kind() == Kind::Token(Token::Semicolon)
        }
    }
    let text = format!("a;b;{}?;c;", "d".repeat(100_000));
    let d = Document::new(Units, &u(&text));
    assert_eq!(d.diagnostics().len(), 1);
    ASKED.set(0);
    let next = d.edit(0..0, &u("'")).unwrap();
    assert_eq!(next.work().mode, Mode::Full);
    assert!(ASKED.get() < 100_000 / 8, "{}", ASKED.get());
}
/// Only the first 128 errors are listed. The tree has the ones after them.
#[test]
fn a_full_list_is_filled_from_the_tree() {
    for n in [127, 128, 129, 300] {
        let mut text = u(&"?;a;;".repeat(n));
        let mut d = Document::new(Program, &text);
        // Repair errors at the start and further on, then break them again.
        for (at, unit) in [(0, 98), (300, 98), (5, 98), (0, 63), (5, 63), (300, 63)] {
            let Some(old) = text.get_mut(at) else {
                continue;
            };
            *old = unit;
            d = d.edit(at..at + 1, &[unit]).unwrap();
            verify(&d, &text);
            assert_eq!(d.work().mode, Mode::Siblings);
        }
    }
}
#[test]
#[should_panic(expected = "zero-width tokens in a row")]
fn a_grammar_that_never_advances_is_stopped() {
    #[derive(Clone, Copy)]
    struct Stuck;
    impl Grammar for Stuck {
        type Token = Token;
        type Node = Node;
        type Entry = ();
        const DEPTH: usize = usize::MAX;
        fn root(self) {}
        fn error_kinds(self) -> (Node, Token) {
            (Node::Program, Token::Bad)
        }
        fn parse(self, _: (), b: &mut Builder<'_, Self>) -> Result<(), usize> {
            Err(b.position())
        }
        // Waits for a word that never comes.
        fn recover(self, b: &mut Builder<'_, Self>) -> bool {
            while b.peek() != Some(97) {
                b.issue(Token::Missing, 0)
            }
            true
        }
    }
    Document::new(Stuck, &u(";"));
}
