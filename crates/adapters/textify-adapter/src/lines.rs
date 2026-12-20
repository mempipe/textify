//! Compatibility layer for the v4 fixture protocol and JavaScript adapter.
pub use textify_markdown::Markdown;
pub use textify_mermaid::Mermaid as Outline;
use textify_mermaid::{LexerState, Mode};
pub(crate) use textify_mermaid::{MermaidSyntax, MermaidToken};
pub use textify_syntax::Document;
use textify_syntax::{Kind, TokenKind};
/// The protocol's numbers. Frontmatter came after them, so it follows the
/// tokens, with one number for every YAML line and one for every YAML token.
/// Gantt charts came next: their lines, then their tokens.
pub(crate) fn kind_id(k: Kind<MermaidToken, MermaidSyntax>) -> usize {
    let gantt = MermaidToken::Name.id() as usize;
    match k {
        Kind::Document => 0,
        Kind::Branch => 1,
        Kind::Node(MermaidSyntax::Item) => 2,
        Kind::Node(MermaidSyntax::Error) => 3,
        Kind::Node(MermaidSyntax::Trivia) => 4,
        Kind::Node(MermaidSyntax::Header) => 5,
        Kind::Node(MermaidSyntax::Delimiter) => 17,
        Kind::Node(MermaidSyntax::Yaml(_)) => 18,
        Kind::Token(MermaidToken::Yaml(_)) => 19,
        Kind::Node(MermaidSyntax::Section) => 20,
        Kind::Node(MermaidSyntax::Task) => 21,
        Kind::Node(MermaidSyntax::Directive) => 22,
        Kind::Token(t) if (t.id() as usize) < gantt => 6 + t.id() as usize,
        Kind::Token(t) => 23 + t.id() as usize - gantt,
    }
}
/// The protocol's lexer states were 0 and 1, for outside and inside `~~~`.
fn mode_id(state: LexerState) -> u32 {
    use LexerState::*;
    match state {
        Start | Content(Mode::Head | Mode::Body) => 0,
        Content(Mode::Literal) => 1,
        Front(_) => 2,
        Text => 3,
        Directive(..) => 4,
        Content(Mode::Gantt) => 5,
        Content(Mode::Description) => 6,
        Content(Mode::Quote(_)) => 7,
        Content(Mode::Icon) => 8,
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
                mode_id(row.before().0),
                mode_id(row.after().0),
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
#[cfg(test)]
mod tests {
    use super::*;
    /// A token added to Mermaid takes the next number after the tokens. That
    /// number must not be one that frontmatter already has.
    #[test]
    fn a_number_means_one_kind() {
        use MermaidSyntax::{Delimiter, Directive, Error, Header, Item, Section, Task, Trivia};
        let own = |t: &&MermaidToken| !matches!(t, MermaidToken::Yaml(_));
        let mut ids: Vec<_> = MermaidToken::ALL
            .iter()
            .filter(own)
            .map(|&t| kind_id(Kind::Token(t)))
            .collect();
        let lines = [
            Item, Error, Trivia, Header, Delimiter, Section, Task, Directive,
        ];
        ids.extend(lines.map(|n| kind_id(Kind::Node(n))));
        ids.extend([kind_id(Kind::Document), kind_id(Kind::Branch), 18, 19]);
        let count = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), count);
    }
}
