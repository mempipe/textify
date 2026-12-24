// A second grammar, written solely against the generic nested API.
use textify_syntax::{
    TokenKind,
    nested::{Builder, Document, Grammar, Green, Kind, Mode},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lex {
    Open,
    Close,
    Word,
    Invalid,
}
impl TokenKind for Lex {
    const ALL: &'static [Self] = &[Lex::Open, Lex::Close, Lex::Word, Lex::Invalid];
    fn id(self) -> u16 {
        self as u16
    }
}
#[derive(Clone, Copy)]
struct Groups;
fn group(b: &mut Builder<Groups>, depth: usize) -> Result<(), usize> {
    if b.peek() != Some(40) || depth >= 64 {
        return Err(b.position());
    }
    b.start(true);
    b.token(Lex::Open, 1);
    loop {
        if b.reuse() {
            continue;
        }
        match b.peek() {
            Some(40) => group(b, depth + 1)?,
            Some(41) => {
                b.token(Lex::Close, 1);
                b.finish();
                return Ok(());
            }
            Some(_) => b.token(Lex::Word, 1),
            None => return Err(b.position()),
        }
    }
}
impl Grammar for Groups {
    type Token = Lex;
    type Node = bool;
    type Entry = ();
    const DEPTH: usize = 64;
    fn root(self) {}
    fn error_kinds(self) -> (bool, Lex) {
        (false, Lex::Invalid)
    }
    fn parse(self, _: (), b: &mut Builder<Groups>) -> Result<(), usize> {
        group(b, 0)
    }
    /// A group is always read the same, so it needs no separator before it.
    fn item(self, p: &Green<Self>, i: usize) -> bool {
        p.child(i).unwrap().1.kind() == Kind::Node(true)
    }
}
#[test]
fn independent_grammar() {
    let tail = "(b)".repeat(100);
    let s: Vec<_> = format!("((a){tail})").encode_utf16().collect();
    let d = Document::new(Groups, &s);
    let n = d.edit(2..3, &[99, 100]).unwrap();
    assert_eq!(n.work().mode, Mode::Siblings);
    assert!(n.work().submitted < 16);
    assert!(
        n.green()
            .child(2)
            .unwrap()
            .1
            .shares(d.green().child(2).unwrap().1)
    );
    assert_eq!(
        String::from_utf16(&n.green().source()).unwrap(),
        format!("((cd){tail})")
    );
}
/// A run of items can move to another depth, but not past the limit.
#[test]
fn items_that_move_deeper() {
    let units = |s: &str| s.encode_utf16().collect::<Vec<_>>();
    let nested = format!("{}{}", "(".repeat(30), ")".repeat(30));
    let text = format!("({})", nested.repeat(10));
    for extra in [10, 33, 34, 50] {
        let open = units(&"(".repeat(extra));
        let d = Document::new(Groups, &units(&text));
        let deeper = d.edit(0..0, &open).unwrap();
        let end = deeper.width();
        let closed = deeper.edit(end..end, &units(&")".repeat(extra))).unwrap();
        let fresh = Document::new(Groups, &closed.green().source());
        assert_eq!(closed.diagnostics(), fresh.diagnostics());
        assert_eq!(closed.green().child_count(), fresh.green().child_count());
        assert_eq!(closed.error().is_some(), extra + 31 > 64);
        // Wrapping the list all at once can reuse its groups.
        let list = units(&format!("{}(a){text}", "(".repeat(extra)));
        let wrapped = units(&format!(
            "{}{}",
            String::from_utf16(&list).unwrap(),
            ")".repeat(extra)
        ));
        let d = Document::new(Groups, &wrapped);
        let e = d.edit(extra + 1..extra + 2, &units("bc")).unwrap();
        assert_eq!(
            e.error(),
            Document::new(Groups, &e.green().source()).error()
        );
    }
}
