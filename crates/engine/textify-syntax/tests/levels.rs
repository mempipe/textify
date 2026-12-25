//! Lines that open a branch, end some, or stay in the innermost one. After any
//! edit, the tree must equal a fresh parse's.
use std::ops::Range;
use textify_syntax::{
    Document, ElementKind, Language, Lexer, Parser, Place, Syntax, Token, TokenKind, TokenSink,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Text;
impl TokenKind for Text {
    const ALL: &'static [Self] = &[Text];
    fn id(self) -> u16 {
        0
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Opens,
    Ends,
    Stays,
}
/// `2` opens a branch at level 2, `)2` ends those at 2 and deeper, and `x`
/// stays. After `)2`, a line that would be deeper is at 2 too.
#[derive(Clone, Copy)]
struct Levels;
fn digit(c: u16) -> usize {
    usize::from(c - 48)
}
fn below(level: usize, limit: Option<usize>) -> usize {
    limit.map_or(level, |limit| level.min(limit))
}
impl Lexer for Levels {
    type Kind = Text;
    /// The level that the line before ended.
    type State = Option<usize>;
    fn lex(self, line: &[u16], limit: &mut Option<usize>, out: &mut TokenSink<Text>) {
        *limit = match line {
            [41, c, ..] => Some(below(digit(*c), *limit)),
            [120, ..] => *limit,
            _ => None,
        };
        out.emit(Text, line.len())
    }
}
impl Parser for Levels {
    type Token = Text;
    type Kind = Line;
    fn parse(self, line: &[u16], _: &[Token<Text>]) -> Syntax<Line> {
        let (kind, level) = match line {
            [41, c, ..] => (Line::Ends, digit(*c)),
            [120, ..] => (Line::Stays, 0),
            [c, ..] => (Line::Opens, digit(*c)),
            _ => unreachable!(),
        };
        Syntax { kind, level }
    }
}
impl Language for Levels {
    type Token = Text;
    type Syntax = Line;
    type Lexer = Levels;
    type Parser = Levels;
    fn lexer(self) -> Levels {
        self
    }
    fn parser(self) -> Levels {
        self
    }
    fn place(self, s: &Syntax<Line>, limit: Option<usize>) -> Place {
        match s.kind {
            Line::Opens => Place::Opens(below(s.level, limit)),
            Line::Ends => Place::Ends(below(s.level, limit)),
            Line::Stays => limit.map_or(Place::Stays, Place::Ends),
        }
    }
}

const LINES: [&str; 7] = ["1\n", "2\n", "3\n", ")1\n", ")2\n", ")3\n", "x\n"];
fn u(lines: &[usize]) -> Vec<u16> {
    lines
        .iter()
        .flat_map(|&i| LINES[i].encode_utf16())
        .collect()
}
fn tree(d: &Document<Levels>) -> Vec<(ElementKind<Levels>, Range<usize>, usize)> {
    let mut out = vec![];
    d.visit_tree(&mut |kind, range, depth| out.push((kind, range, depth)));
    out
}
/// Replace whole lines, and compare the tree with a fresh one.
fn check(
    d: &Document<Levels>,
    lines: &[usize],
    at: Range<usize>,
    new: &[usize],
) -> Document<Levels> {
    let from = u(&lines[..at.start]).len();
    let to = u(&lines[..at.end]).len();
    let next = d.edit(from..to, &u(new)).unwrap();
    let after = [&lines[..at.start], new, &lines[at.end..]].concat();
    assert!(
        tree(&next) == tree(&Document::new(Levels, &u(&after))),
        "{lines:?}, {at:?} to {new:?}"
    );
    next
}

#[test]
fn a_line_can_end_branches_without_opening_one() {
    use textify_syntax::Kind::{Branch, Document as Root, Node};
    let d = Document::new(
        Levels,
        &"1\n2\n3\nx\n)3\n)2\n".encode_utf16().collect::<Vec<_>>(),
    );
    let nodes: Vec<_> = tree(&d)
        .into_iter()
        .filter(|(kind, ..)| !matches!(kind, textify_syntax::Kind::Token(_)))
        .map(|(kind, _, depth)| (kind, depth))
        .collect();
    assert_eq!(
        nodes,
        [
            (Root, 0),
            (Branch, 1),
            (Node(Line::Opens), 2),
            (Branch, 2),
            (Node(Line::Opens), 3),
            (Branch, 3),
            (Node(Line::Opens), 4),
            (Node(Line::Stays), 4),
            // `)3` is still in 2, and `)2` is only in 1.
            (Node(Line::Ends), 3),
            (Node(Line::Ends), 2),
        ]
    );
}
#[test]
fn every_edit_of_a_few_lines() {
    let n = LINES.len();
    for count in 0..=4u32 {
        for seed in 0..n.pow(count) {
            let lines: Vec<_> = (0..count).map(|i| seed / n.pow(i) % n).collect();
            let d = Document::new(Levels, &u(&lines));
            for at in 0..=lines.len() {
                for new in 0..n {
                    check(&d, &lines, at..at, &[new]);
                    if at < lines.len() {
                        check(&d, &lines, at..at + 1, &[new]);
                    }
                }
                for end in at + 1..=lines.len() {
                    check(&d, &lines, at..end, &[]);
                }
            }
        }
    }
}
#[test]
fn streams_of_edits_in_long_runs() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut random = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below as u64) as usize
    };
    for _ in 0..20 {
        // Mostly the same two lines, so that branches have many children.
        let common = [random(7), random(7)];
        let some = |random: &mut dyn FnMut(usize) -> usize, count| -> Vec<_> {
            (0..count)
                .map(|_| match random(20) {
                    0 => random(7),
                    i => common[i % 2],
                })
                .collect()
        };
        let mut lines = some(&mut random, 500);
        let mut d = Document::new(Levels, &u(&lines));
        for _ in 0..100 {
            let at = random(lines.len() + 1);
            let end = (at + random(3)).min(lines.len());
            let count = random(3);
            let new = some(&mut random, count);
            d = check(&d, &lines, at..end, &new);
            lines.splice(at..end, new);
        }
    }
}
