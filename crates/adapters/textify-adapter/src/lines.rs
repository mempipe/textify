//! Compatibility layer for the v4 fixture protocol and JavaScript adapter.
pub use textify_markdown::Markdown;
pub use textify_mermaid::Mermaid as Outline;
pub(crate) use textify_mermaid::{MermaidSyntax, MermaidToken};
pub use textify_syntax::Document;
use textify_syntax::{Kind, TokenKind};
pub(crate) fn kind_id(k: Kind<MermaidToken, MermaidSyntax>) -> usize {
    match k {
        Kind::Document => 0,
        Kind::Branch => 1,
        Kind::Node(MermaidSyntax::Item) => 2,
        Kind::Node(MermaidSyntax::Error) => 3,
        Kind::Node(MermaidSyntax::Trivia) => 4,
        Kind::Node(MermaidSyntax::Header) => 5,
        Kind::Token(t) => 6 + t.id() as usize,
    }
}
pub trait OutlineWire {
    fn dump(&self) -> Vec<u32>;
    fn walk(&self) -> usize;
}
impl OutlineWire for Document<Outline> {
    fn dump(&self) -> Vec<u32> {
        let mut out = vec![self.width() as u32, self.line_count() as u32];
        for i in 0..self.line_count() {
            let (start, row) = self.line(i).unwrap();
            out.extend([
                start as u32,
                row.before().0 as u32,
                row.after().0 as u32,
                row.before().1 as u32,
                row.after().1 as u32,
            ]);
        }
        let mut stack = vec![(self.green().clone(), 0usize)];
        while let Some((g, start)) = stack.pop() {
            let id = kind_id(g.kind());
            out.extend([
                id as u32,
                start as u32,
                (start + g.width()) as u32,
                g.child_count() as u32,
            ]);
            if g.is_token() {
                out.extend(g.text().unwrap().iter().map(|&c| c as u32))
            }
            for i in (0..g.child_count()).rev() {
                let (p, c) = g.child(i).unwrap();
                stack.push((c, start + p))
            }
        }
        out
    }

    fn walk(&self) -> usize {
        self.red()
            .leaves()
            .map(|n| n.green().text().unwrap().len())
            .sum()
    }
}
