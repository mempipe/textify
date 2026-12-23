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
    if b.peek() != Some(40) || depth > 64 {
        return Err(b.position());
    }
    b.start();
    b.token(Lex::Open, 1);
    loop {
        match b.peek() {
            Some(40) => group(b, depth + 1)?,
            Some(41) => {
                b.token(Lex::Close, 1);
                b.finish(true);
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
    fn root(self) {}
    fn error_kinds(self) -> (bool, Lex) {
        (false, Lex::Invalid)
    }
    fn parse(self, _: (), groups: &[bool], b: &mut Builder<Groups>) -> Result<(), usize> {
        group(b, groups.len())
    }
    fn restart(self, p: &Green<Self>, i: usize) -> Option<()> {
        (p.child(i)?.1.kind() == Kind::Node(true)).then_some(())
    }
}
#[test]
fn independent_grammar() {
    let s: Vec<_> = "((a)(b))".encode_utf16().collect();
    let d = Document::new(Groups, &s);
    let n = d.edit(2..3, &[99, 100]).unwrap();
    assert_eq!(n.work().mode, Mode::Subtree);
    assert_eq!(n.work().submitted, 4);
    assert!(
        n.green()
            .child(2)
            .unwrap()
            .1
            .shares(d.green().child(2).unwrap().1)
    );
    assert_eq!(
        String::from_utf16(&n.green().source()).unwrap(),
        "((cd)(b))"
    );
}
