use textify_mermaid::{MermaidSyntax, MermaidToken};
use textify_syntax::{Kind, TokenKind};
/// The numbers that `openOutline` turns into names. Frontmatter came after the
/// first tokens, so it follows them, with one number for every YAML line and
/// one for every YAML token. Gantt charts came next: their lines, then their
/// tokens.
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
