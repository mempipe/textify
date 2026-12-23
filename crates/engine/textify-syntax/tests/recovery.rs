//! Errors in a grammar of statements. Each one is a word and a `;`, in its own
//! group. A capital starts a new word. No separator stands between two
//! statements, so a missing word at the start of one sits exactly where the one
//! before it ends, and a missing `;` sits where the next one starts.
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
enum Node {
    Program,
    Statement,
}
#[derive(Clone, Copy)]
struct Program;
impl Grammar for Program {
    type Token = Token;
    type Node = Node;
    /// Whether the text ends where the document does.
    type Entry = bool;
    fn root(self) -> bool {
        true
    }
    fn error_kinds(self) -> (Node, Token) {
        (Node::Program, Token::Bad)
    }
    fn parse(self, last: bool, _: usize, b: &mut Builder<'_, Self>) -> Result<(), usize> {
        statements(b, last, true)
    }
    fn recover(self, last: bool, _: usize, b: &mut Builder<'_, Self>) -> bool {
        statements(b, last, false).is_ok()
    }
    /// The statements the edit touches. An insertion between two is in the first.
    fn window(self, program: &Green<Self>, edit: Range<usize>) -> Option<Window<bool>> {
        if program.kind() != Kind::Node(Node::Program) {
            return None;
        }
        let first = program.covering(edit.start.saturating_sub(usize::from(edit.is_empty())))?;
        let end = match edit.is_empty() {
            true => first + 1,
            false => program.covering(edit.end - 1)? + 1,
        };
        Some(Window {
            children: first..end,
            entry: end == program.child_count(),
        })
    }
}
fn statements(b: &mut Builder<'_, Program>, last: bool, strict: bool) -> Result<(), usize> {
    b.start();
    while !b.remaining().is_empty() {
        b.start();
        let s = b.remaining();
        let ends = |&i: &usize| s[i] == 59 || i > 0 && matches!(s[i], 65..=90);
        let width = (0..s.len()).find(ends).unwrap_or(s.len());
        let word = s[..width].iter().all(|c| matches!(c, 65..=90 | 97..=122));
        match (width, word) {
            (0, _) | (_, false) if strict => return Err(b.position()),
            (0, _) => b.issue(Token::Missing, 0),
            (_, false) => b.issue(Token::Bad, width),
            _ => b.token(Token::Word, width),
        }
        match b.peek() {
            Some(59) => b.token(Token::Semicolon, 1),
            None if !last => return Err(b.position()),
            _ if strict => return Err(b.position()),
            _ => b.issue(Token::Missing, 0),
        }
        b.finish(Node::Statement);
    }
    b.finish(Node::Program);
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
        let text = u(text);
        let opened = Document::new(Program, &text);
        for i in 0..=text.len() {
            for j in i..=text.len().min(i + 4) {
                for insert in ["", "x", "X", ";", "?", ";;", "y;?"] {
                    let insert = u(insert);
                    let mut next = text.clone();
                    next.splice(i..j, insert.iter().copied());
                    let edited = opened.edit(i..j, &insert).unwrap();
                    verify(&edited, &next);
                    // A second edit relies on the errors the first one kept.
                    for k in 0..next.len() {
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
#[should_panic(expected = "zero-width tokens in a row")]
fn a_grammar_that_never_advances_is_stopped() {
    #[derive(Clone, Copy)]
    struct Stuck;
    impl Grammar for Stuck {
        type Token = Token;
        type Node = Node;
        type Entry = ();
        fn root(self) {}
        fn error_kinds(self) -> (Node, Token) {
            (Node::Program, Token::Bad)
        }
        fn parse(self, _: (), _: usize, b: &mut Builder<'_, Self>) -> Result<(), usize> {
            Err(b.position())
        }
        // Waits for a word that never comes.
        fn recover(self, _: (), _: usize, b: &mut Builder<'_, Self>) -> bool {
            while b.peek() != Some(97) {
                b.issue(Token::Missing, 0)
            }
            true
        }
    }
    Document::new(Stuck, &u(";"));
}
