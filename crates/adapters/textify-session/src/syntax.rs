//! Syntax in whichever language a session edits.
use super::Session;
use std::ops::Range;
use textify_json::{JsonNode, JsonToken};
use textify_markdown::{MarkdownSyntax, MarkdownToken};
use textify_mermaid::{MermaidSyntax, MermaidToken};
use textify_syntax::{Diagnostic, Kind, nested};
use textify_yaml::{YamlSyntax, YamlToken};

/// A token of the language its text is in. A diagram's tokens are Mermaid's
/// in a Markdown fence too, and frontmatter's are YAML's.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Token {
    Markdown(MarkdownToken),
    Mermaid(MermaidToken),
    Yaml(YamlToken),
    Json(JsonToken),
}
/// A line of the language its text is in, or a JSON group.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Node {
    Markdown(MarkdownSyntax),
    Mermaid(MermaidSyntax),
    Yaml(YamlSyntax),
    Json(JsonNode),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Element {
    pub kind: Kind<Token, Node>,
    pub range: Range<usize>,
}

impl From<YamlToken> for Token {
    fn from(k: YamlToken) -> Self {
        Self::Yaml(k)
    }
}
impl From<MermaidToken> for Token {
    fn from(k: MermaidToken) -> Self {
        match k {
            MermaidToken::Yaml(k) => k.into(),
            k => Self::Mermaid(k),
        }
    }
}
impl From<MarkdownToken> for Token {
    fn from(k: MarkdownToken) -> Self {
        match k {
            MarkdownToken::Guest(k) => k.into(),
            MarkdownToken::Yaml(k) => k.into(),
            k => Self::Markdown(k),
        }
    }
}
impl From<JsonToken> for Token {
    fn from(k: JsonToken) -> Self {
        Self::Json(k)
    }
}
impl From<YamlSyntax> for Node {
    fn from(k: YamlSyntax) -> Self {
        Self::Yaml(k)
    }
}
impl From<MermaidSyntax> for Node {
    fn from(k: MermaidSyntax) -> Self {
        match k {
            MermaidSyntax::Yaml(k) => k.into(),
            k => Self::Mermaid(k),
        }
    }
}
impl From<MarkdownSyntax> for Node {
    fn from(k: MarkdownSyntax) -> Self {
        match k {
            MarkdownSyntax::Guest(k) => k.into(),
            MarkdownSyntax::Yaml(k) => k.into(),
            k => Self::Markdown(k),
        }
    }
}

fn line<K: Into<Token>, N: Into<Node>>(kind: Kind<K, N>) -> Kind<Token, Node> {
    match kind {
        Kind::Document => Kind::Document,
        Kind::Branch => Kind::Branch,
        Kind::Node(k) => Kind::Node(k.into()),
        Kind::Token(k) => Kind::Token(k.into()),
    }
}
fn json(kind: nested::Kind<JsonToken, JsonNode>) -> Kind<Token, Node> {
    match kind {
        nested::Kind::Node(k) => Kind::Node(Node::Json(k)),
        nested::Kind::Token(k) => Kind::Token(k.into()),
    }
}
fn token(kind: impl Into<Token>, range: Range<usize>) -> Element {
    Element {
        kind: Kind::Token(kind.into()),
        range,
    }
}
fn list<K: Into<Token>>(errors: Vec<Diagnostic<K>>) -> Vec<Element> {
    errors.into_iter().map(|d| token(d.kind, d.range)).collect()
}
/// Each of these is `None` for plain text, and for a range outside the text.
impl Session {
    /// The token that holds the unit at a position, then everything around it,
    /// up to the document. Empty at the end of the text, where there is no unit.
    /// Missing syntax holds none either. [`Self::tokens`] finds it.
    pub fn path_at(&self, pos: usize) -> Option<Vec<Element>> {
        let around = self.tree(pos..pos)?.into_iter().rev().map(|(_, e)| e);
        Some(around.filter(|e| e.range.contains(&pos)).collect())
    }
    /// The tokens that overlap a range, in order. Missing syntax has an empty
    /// range, and is included at either end too.
    pub fn tokens(&self, range: Range<usize>) -> Option<Vec<Element>> {
        let mut out = Vec::new();
        match self {
            Self::Plain(_) => None,
            Self::Mermaid(s) => s
                .syntax()
                .visit_tokens(range, &mut |k, r| out.push(token(k, r))),
            Self::Markdown(s) => s
                .syntax()
                .visit_tokens(range, &mut |k, r| out.push(token(k, r))),
            Self::Json(s) => s
                .syntax()
                .visit_tokens(range, &mut |k, r| out.push(token(k, r))),
        }?;
        Some(out)
    }
    /// What overlaps a range or touches it: every line, group, token and element
    /// inside a line, parents first, each after its depth. An element holds what
    /// follows it, up to the next one at its depth or less. The tokens are the
    /// text, in order. The document and its branches are in the session's
    /// language. An error for what a diagram never closes isn't in the tree at the
    /// end of the text. [`Self::tokens`] has it.
    pub fn tree(&self, range: Range<usize>) -> Option<Vec<(usize, Element)>> {
        let mut out = Vec::new();
        let mut add = |kind, range, depth| out.push((depth, Element { kind, range }));
        match self {
            Self::Plain(_) => None,
            Self::Mermaid(s) => s
                .syntax()
                .visit_tree(range, &mut |k, r, d| add(line(k), r, d)),
            Self::Markdown(s) => s
                .syntax()
                .visit_tree(range, &mut |k, r, d| add(line(k), r, d)),
            Self::Json(s) => s
                .syntax()
                .visit_tree(range, &mut |k, r, d| add(json(k), r, d)),
        }?;
        Some(out)
    }
    /// The errors among [`Self::tokens`]. JSON lists only a document's first
    /// 128 errors, so a later range can miss some.
    pub fn diagnostics(&self, range: Range<usize>) -> Option<Vec<Element>> {
        match self {
            Self::Plain(_) => None,
            Self::Mermaid(s) => s.syntax().diagnostics_in(range).map(list),
            Self::Markdown(s) => s.syntax().diagnostics_in(range).map(list),
            Self::Json(s) => s.syntax().diagnostics_in(range).map(list),
        }
    }
}
