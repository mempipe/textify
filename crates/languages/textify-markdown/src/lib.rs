//! CommonMark, GFM's tables, task lists and strikethrough, GitHub's footnotes,
//! Obsidian's wiki links, and hashtags and mentions, with optional guest parsing.
//!
//! A line is read with the quotes, items and footnotes that are open before it.
//! What is in a paragraph, a heading or a table isn't kept. [`Language::inside`]
//! reads it.
//!
//! These differ from the specifications:
//!
//! - `[text]` is always a link, whether or not the document defines it. Only in a
//!   link with an address is it text.
//! - `[[text]]` is a wiki link.
//! - `[^text]` is always a reference to a footnote.
//! - `#name` and `@name` are a hashtag and a mention, also with a value, as in
//!   `#name(value)`. Nothing in them is read as Markdown.
//! - At most 64 quotes, items and footnotes can be open. Deeper marks are text.
//! - An element starts and ends between two units. So a tab that is partly the
//!   space of an item's mark is all of it.
//! - `&name;` is an entity with any name.
//! - An underline below a definition that is longer than a line is part of it,
//!   and opens a branch as a heading does.
//! - Only `\n` ends a line, also after a `\r`.
//!
//! A file may start with frontmatter, between two `---` lines. With the `yaml`
//! feature its lines are lexed as YAML. Without it they are `Code`. If no line
//! closes it, the first one is a rule.
use std::{ops::Range, sync::Arc};
#[cfg(feature = "mermaid")]
use textify_mermaid::{Mermaid, MermaidSyntax, MermaidToken as M};
use textify_syntax::{
    ElementKind, Group, Language, Lexer, Line, Place, Syntax, Token, TokenKind, TokenSink,
};
mod block;
mod inline;
mod punctuation;
pub use block::HtmlEnd;
#[cfg(feature = "yaml")]
use textify_yaml::{YamlSyntax, YamlToken as Y};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkdownToken {
    Text,
    Hashes,
    Eol,
    CodeFence,
    EndFence,
    Code,
    /// A `---` line that opens or closes frontmatter.
    Dashes,
    /// The `>` of a quote.
    QuoteMark,
    /// The `-` or `1.` of an item.
    ListMark,
    /// Space before or after a mark, or at the start of a line. Also a byte order
    /// mark at the start of the file.
    Indent,
    /// A paragraph's text after its first line. The tree has it as `Text`.
    More,
    /// The line below an underlined heading.
    Underline,
    /// The line below a table's header.
    Delimiters,
    /// A table's row after those two. The tree has its cells.
    Cells,
    /// A line across the page, such as `***`.
    Rule,
    /// Code that is indented, without a fence.
    Indented,
    /// What comes after an opening fence, such as `js`.
    Info,
    Html,
    /// The `*` or `_` around emphasis.
    EmphasisMark,
    StrikeMark,
    CodeMark,
    /// What is around the parts of a link, an image, a definition or a footnote.
    LinkMark,
    Url,
    /// The title of a link, with its quotes.
    Title,
    /// The name of a definition or a footnote.
    Label,
    Escape,
    Entity,
    /// The spaces or the `\\` before a line break that stays one.
    HardBreak,
    /// `[ ]` or `[x]` at the start of an item.
    TaskMark,
    /// The `|` between a table's cells.
    CellMark,
    /// What a wiki link names before its `#` or `|`.
    Target,
    /// What a wiki link has after its first `#`.
    Fragment,
    /// The `#`, `@`, `/`, `(` and `)` around the parts of a hashtag, a mention or an
    /// extension.
    NameMark,
    /// One part of their name, as it is written. [`name`] reads it.
    Name,
    /// What is in their parentheses, as it is written.
    Value,
    #[cfg(feature = "mermaid")]
    Guest(M),
    #[cfg(feature = "yaml")]
    Yaml(Y),
}
use MarkdownToken::*;
const PLAIN: [MarkdownToken; 35] = [
    Text,
    Hashes,
    Eol,
    CodeFence,
    EndFence,
    Code,
    Dashes,
    QuoteMark,
    ListMark,
    Indent,
    More,
    Underline,
    Delimiters,
    Cells,
    Rule,
    Indented,
    Info,
    Html,
    EmphasisMark,
    StrikeMark,
    CodeMark,
    LinkMark,
    Url,
    Title,
    Label,
    Escape,
    Entity,
    HardBreak,
    TaskMark,
    CellMark,
    Target,
    Fragment,
    NameMark,
    Name,
    Value,
];
#[cfg(feature = "mermaid")]
const GUEST: usize = M::ALL.len();
#[cfg(not(feature = "mermaid"))]
const GUEST: usize = 0;
#[cfg(feature = "yaml")]
const YAML: usize = Y::ALL.len();
#[cfg(not(feature = "yaml"))]
const YAML: usize = 0;
const KINDS: [MarkdownToken; PLAIN.len() + GUEST + YAML] = {
    let mut all = [Text; PLAIN.len() + GUEST + YAML];
    let mut i = 0;
    while i < PLAIN.len() {
        all[i] = PLAIN[i];
        i += 1
    }
    #[cfg(feature = "mermaid")]
    {
        let mut i = 0;
        while i < GUEST {
            all[PLAIN.len() + i] = Guest(M::ALL[i]);
            i += 1
        }
    }
    #[cfg(feature = "yaml")]
    {
        let mut i = 0;
        while i < YAML {
            all[PLAIN.len() + GUEST + i] = Yaml(Y::ALL[i]);
            i += 1
        }
    }
    all
};
impl TokenKind for MarkdownToken {
    const ALL: &'static [Self] = &KINDS;
    fn id(self) -> u16 {
        match self {
            Text => 0,
            Hashes => 1,
            Eol => 2,
            CodeFence => 3,
            EndFence => 4,
            Code => 5,
            Dashes => 6,
            QuoteMark => 7,
            ListMark => 8,
            Indent => 9,
            More => 10,
            Underline => 11,
            Delimiters => 12,
            Cells => 13,
            Rule => 14,
            Indented => 15,
            Info => 16,
            Html => 17,
            EmphasisMark => 18,
            StrikeMark => 19,
            CodeMark => 20,
            LinkMark => 21,
            Url => 22,
            Title => 23,
            Label => 24,
            Escape => 25,
            Entity => 26,
            HardBreak => 27,
            TaskMark => 28,
            CellMark => 29,
            Target => 30,
            Fragment => 31,
            NameMark => 32,
            Name => 33,
            Value => 34,
            #[cfg(feature = "mermaid")]
            Guest(k) => PLAIN.len() as u16 + k.id(),
            #[cfg(feature = "yaml")]
            Yaml(k) => (PLAIN.len() + GUEST) as u16 + k.id(),
        }
    }
    fn is_literal(self, _s: &[u16]) -> bool {
        match self {
            Eol | Hashes | EndFence | Dashes | QuoteMark | ListMark => true,
            #[cfg(feature = "mermaid")]
            Guest(k) => k.is_literal(_s),
            #[cfg(feature = "yaml")]
            Yaml(k) => k.is_literal(_s),
            _ => false,
        }
    }
    fn is_error(self) -> bool {
        match self {
            #[cfg(feature = "mermaid")]
            Guest(k) => k.is_error(),
            #[cfg(feature = "yaml")]
            Yaml(k) => k.is_error(),
            _ => false,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkdownSyntax {
    Heading,
    Paragraph,
    Code,
    Fence,
    Trivia,
    /// A `---` line that opens or closes frontmatter.
    Delimiter,
    /// A group for each of these, from its first mark.
    Quote,
    List,
    OrderedList,
    Item,
    /// A paragraph's line after its first one.
    Text,
    /// A paragraph that the line below it makes a heading.
    SetextHeading,
    Underline,
    TableDelimiter,
    TableRow,
    Rule,
    /// A line of indented code. Each line is an element.
    Indented,
    /// A line in an HTML block.
    Html,
    HtmlBlock,
    /// These are found by [`Language::inside`].
    Table,
    TableHeader,
    Cell,
    /// `[label]: address`, for the links with that label.
    Definition,
    Emphasis,
    Strong,
    Strikethrough,
    CodeSpan,
    Link,
    Image,
    /// `<https://an.address>`
    Autolink,
    /// `[[target#fragment|alias]]`, as in Obsidian. Each part can be missing.
    WikiLink,
    /// The same after a `!`.
    Embed,
    /// `[^label]: text`, with the blocks below it. A group, as an item is.
    Footnote,
    /// `[^label]`, whether or not there is a footnote with that label.
    FootnoteReference,
    /// `#a/name` or `#a/name(value)`.
    Hashtag,
    /// `@a/name`
    Mention,
    /// `@name(value)`, if the application recognizes the name. Without the last `)`
    /// it ends after the first one, and what follows is read as usual.
    Extension,
    #[cfg(feature = "mermaid")]
    Guest(MermaidSyntax),
    /// A line of frontmatter.
    #[cfg(feature = "yaml")]
    Yaml(YamlSyntax),
}
/// Where the YAML of frontmatter is.
#[cfg(feature = "yaml")]
pub type Front = textify_yaml::State;
#[cfg(not(feature = "yaml"))]
pub type Front = ();
// Not `Front::default()`: clippy rejects a unit value passed to a function,
// which is what that is without YAML.
#[cfg(feature = "yaml")]
const OPENED: Mode = Mode::Front(textify_yaml::State::START);
#[cfg(not(feature = "yaml"))]
const OPENED: Mode = Mode::Front(());
/// Each line keeps two of these, so they stay small. That is why a `u16` in one is
/// two bytes here: its alignment would make them larger.
#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Before the first line.
    #[default]
    Start,
    /// The same, if that line opens frontmatter.
    Opens,
    Front(Front),
    /// Between blocks.
    Prose,
    /// Right after an item's mark, with nothing in the item yet.
    Empty,
    /// After that, a blank line. The item can't hold anything now.
    Gone,
    Paragraph {
        /// The cells of its last line, if that can be a table's header.
        cells: [u8; 2],
        /// Whether each line so far is a definition. A line below them doesn't
        /// make them a heading.
        defined: bool,
    },
    Table,
    Code {
        tilde: bool,
        len: [u8; 2],
    },
    Html(HtmlEnd),
    #[cfg(feature = "mermaid")]
    /// With the number of marks that opened it, which is negative for `~`. With more
    /// than 127, a fence is code.
    Mermaid(i8, textify_mermaid::LexerState),
}
impl Mode {
    fn guest(self) -> bool {
        #[cfg(feature = "mermaid")]
        return matches!(self, Self::Mermaid(..));
        #[cfg(not(feature = "mermaid"))]
        false
    }
}
/// A quote, an item or a footnote that lines can be in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Container {
    Quote,
    /// The marker's last character, which is the same for a whole list, and how
    /// far its text is indented.
    Item {
        mark: u8,
        width: u8,
    },
    Footnote,
}
/// The open quotes, items and footnotes, from the outermost in. Lines share it.
#[derive(Clone, Default, Debug, Eq, PartialEq)]
pub struct Stack(Option<Arc<[Container]>>);
impl Stack {
    fn new(open: &[Container]) -> Self {
        Self((!open.is_empty()).then(|| open.into()))
    }
    pub fn open(&self) -> &[Container] {
        self.0.as_deref().unwrap_or_default()
    }
}
#[derive(Clone, Default, Debug, Eq, PartialEq)]
pub struct State {
    pub mode: Mode,
    pub stack: Stack,
}
/// What the block reader gives: a token, or the end of a diagram. The error for
/// what a diagram never closes has no width, and can come before a line's marks.
enum Lead {
    Token(MarkdownToken),
    #[cfg_attr(not(feature = "mermaid"), allow(unused))]
    End,
}
/// The parts of each name that makes a mention an extension.
type Extensions = Vec<Vec<Vec<u16>>>;
#[derive(Clone, Copy)]
pub struct Markdown {
    // Each line has a copy, so this is one pointer.
    extensions: Option<&'static Extensions>,
}
/// Markdown without extensions.
#[allow(non_upper_case_globals)]
pub const Markdown: Markdown = Markdown { extensions: None };
impl Markdown {
    /// Markdown where `@name(` starts an extension, for each of these names. A name
    /// is its parts without quotes and backslashes, such as `["schedule", "due date"]`.
    ///
    /// The names stay in memory until the program ends. So call this once, and use
    /// the result for every document.
    pub fn with_extensions(names: &[&[&str]]) -> Self {
        let part = |part: &&str| part.encode_utf16().collect();
        let names: Extensions = names
            .iter()
            .map(|name| name.iter().map(part).collect())
            .collect();
        Self {
            extensions: Some(Box::leak(Box::new(names))),
        }
    }
}
/// What a [`Name`] says, without its quotes and backslashes. Two names are the same
/// if each of their parts is. A `/` in a part doesn't divide it.
pub fn name(part: &[u16]) -> Vec<u16> {
    inline::decoded(part).collect()
}
impl Language for Markdown {
    type Token = MarkdownToken;
    type Syntax = MarkdownSyntax;
    type Lexer = Self;
    fn lexer(self) -> Self {
        self
    }
    fn parse(self, line: &[u16], t: &[Token<MarkdownToken>]) -> Syntax<MarkdownSyntax> {
        use MarkdownSyntax as N;
        let mut items = 0;
        let mut at = 0;
        let mut first = Eol;
        let mut width = 0;
        for t in t.iter().filter(|t| t.width > 0) {
            first = t.kind;
            width = t.width;
            match t.kind {
                QuoteMark | Indent | Label => {}
                kind if opens(kind, line[at]) => items += 1,
                LinkMark => {}
                _ => break,
            }
            at += t.width
        }
        let mut level = 0;
        let kind = match first {
            CodeFence => N::Fence,
            EndFence => {
                level = CLOSES;
                N::Fence
            }
            #[cfg(feature = "mermaid")]
            Guest(_) => {
                let mapped = t
                    .iter()
                    .skip_while(|t| !matches!(t.kind, Guest(_)))
                    .map(|t| {
                        let Guest(kind) = t.kind else {
                            unreachable!("guest line mixed with host tokens")
                        };
                        Token {
                            kind,
                            width: t.width,
                        }
                    });
                let guest = Mermaid.classify(mapped);
                return Syntax {
                    kind: N::Guest(guest.kind),
                    level: guest.level,
                };
            }
            #[cfg(feature = "yaml")]
            Yaml(_) => {
                let guest = textify_yaml::Yaml.classify(t.iter().map(|t| {
                    let Yaml(kind) = t.kind else {
                        unreachable!("frontmatter line mixed with host tokens")
                    };
                    Token {
                        kind,
                        width: t.width,
                    }
                }));
                return Syntax {
                    kind: N::Yaml(guest.kind),
                    level: guest.level,
                };
            }
            Dashes => N::Delimiter,
            Code => N::Code,
            Hashes => {
                level = width;
                N::Heading
            }
            Underline => {
                level = if line[at] == 61 { 1 } else { 2 };
                N::Underline
            }
            Delimiters => N::TableDelimiter,
            Cells => N::TableRow,
            More => N::Text,
            Rule => N::Rule,
            Indented => N::Indented,
            Html => N::Html,
            Text => N::Paragraph,
            _ => N::Trivia,
        };
        Syntax {
            kind,
            level: level + ITEMS * items,
        }
    }
    fn place(self, s: &Syntax<MarkdownSyntax>, before: &State, after: &State) -> Place {
        use MarkdownSyntax as N;
        #[cfg(feature = "mermaid")]
        let guest = match s.kind {
            N::Guest(kind) => Some(kind),
            // It can be a line of a diagram in a quote, with nothing after its marks.
            N::Trivia => Some(MermaidSyntax::Trivia),
            // One that opens a fence can be between two diagrams.
            _ => None,
        };
        #[cfg(feature = "mermaid")]
        if let (Some(kind), Mode::Mermaid(_, was), Mode::Mermaid(_, now)) =
            (guest, &before.mode, &after.mode)
        {
            let level = s.level;
            let inside = base(after) + INSIDE;
            return match Mermaid.place(&Syntax { kind, level }, was, now) {
                Place::Stays => Place::Stays,
                Place::Opens(level) => Place::Opens(inside + level),
                Place::Ends(level) => Place::Ends(inside + level),
            };
        }
        let level = match s.kind {
            _ if self.joins(s) => return Place::Stays,
            N::Fence if s.level == CLOSES => return Place::Ends(base(after) + INSIDE),
            #[cfg(feature = "yaml")]
            N::Yaml(_) => return Place::Stays,
            N::Code | N::Delimiter => return Place::Stays,
            // A blank line in a fence is part of it.
            N::Trivia if !matches!(after.mode, Mode::Prose | Mode::Empty | Mode::Gone) => {
                return Place::Stays;
            }
            N::Heading | N::SetextHeading => s.level % ITEMS,
            _ => BLOCK,
        };
        let at = Opened::new(s, before, after);
        match at.first() {
            Some(first) => Place::Opens(first),
            None if s.kind == N::Html && matches!(before.mode, Mode::Html(_)) && !at.ended => {
                Place::Stays
            }
            None if at.leaf(s) => Place::Opens(base(after) + level),
            None => Place::Ends(base(after) + level),
        }
    }
    fn group(self, line: &Line<Self>, index: usize) -> Option<Group<MarkdownSyntax>> {
        use MarkdownSyntax as N;
        let s = &line.syntax;
        #[cfg(feature = "mermaid")]
        if let N::Guest(_) = s.kind {
            let Place::Opens(level) = self.place(s, line.before(), line.after()) else {
                return None;
            };
            // The marks before a diagram's line belong to what holds the fence.
            return (index == 0).then_some(Group {
                level,
                kind: None,
                start: 0,
            });
        }
        if self.place(s, line.before(), line.after()) == Place::Stays || s.level == CLOSES {
            return None;
        }
        let at = Opened::new(s, line.before(), line.after());
        let open = line.after().stack.open();
        // The marks on this line are those of all quotes, and of its new items and
        // footnotes.
        let quotes = |open: &[Container]| open.iter().filter(|c| **c == Container::Quote).count();
        let mark = |n| {
            let mut pos = 0;
            let mut marks = 0;
            for t in line.tokens.iter().filter(|t| t.width > 0) {
                match t.kind {
                    kind if opens(kind, line.source[pos]) => {
                        if marks == n {
                            break;
                        }
                        marks += 1
                    }
                    Indent | LinkMark | Label => {}
                    _ => break,
                }
                pos += t.width
            }
            pos
        };
        let mut left = index;
        for (i, container) in open.iter().enumerate().skip(at.kept) {
            let level = DEEPER * i + BLOCK;
            let start = || mark(quotes(&open[..at.kept]) + i - at.kept);
            let mut next = |level, kind| {
                if left == 0 {
                    return Some(Group {
                        level,
                        kind: Some(kind),
                        start: start(),
                    });
                }
                left -= 1;
                None
            };
            let found = match *container {
                Container::Quote => next(level, N::Quote),
                Container::Footnote => next(level, N::Footnote),
                Container::Item { mark, .. } => {
                    let kind = if matches!(mark, b'.' | b')') {
                        N::OrderedList
                    } else {
                        N::List
                    };
                    (i > at.kept || !at.continues)
                        .then(|| next(level, kind))
                        .flatten()
                        .or_else(|| next(level + ITEM, N::Item))
                }
            };
            if found.is_some() {
                return found;
            }
        }
        if !at.leaf(s) {
            return None;
        }
        let base = base(line.after());
        let start = mark(usize::MAX);
        let block = |kind| Group {
            level: base + BLOCK,
            kind,
            start,
        };
        let section = Group {
            level: base + s.level % ITEMS,
            kind: None,
            start,
        };
        match (s.kind, left) {
            (N::Heading | N::SetextHeading, 0) => Some(section),
            (N::SetextHeading, 1) => Some(block(Some(s.kind))),
            (N::Paragraph, 0) => Some(block(Some(s.kind))),
            (N::Html, 0) => Some(block(Some(N::HtmlBlock))),
            (N::Fence, 0) => Some(block(None)),
            _ => None,
        }
    }
    const BLOCKS: bool = true;
    fn joins(self, s: &Syntax<MarkdownSyntax>) -> bool {
        use MarkdownSyntax::*;
        matches!(s.kind, Text | Underline | TableDelimiter | TableRow)
    }
    fn settle(
        self,
        first: Syntax<MarkdownSyntax>,
        last: Option<&Syntax<MarkdownSyntax>>,
    ) -> Syntax<MarkdownSyntax> {
        use MarkdownSyntax::*;
        if !matches!(first.kind, Paragraph | SetextHeading) {
            return first;
        }
        let (kind, level) = match last {
            Some(last) if last.kind == Underline => (SetextHeading, last.level),
            _ => (Paragraph, 0),
        };
        Syntax {
            kind,
            level: first.level / ITEMS * ITEMS + level,
        }
    }
    fn margin(self, line: &Line<Self>) -> usize {
        margin(line)
    }
    fn inside(
        self,
        rows: &[(usize, &Line<Self>)],
        skip: usize,
        range: &Range<usize>,
        f: &mut dyn FnMut(ElementKind<Self>, Range<usize>, usize),
    ) -> bool {
        inline::inside(self.extensions, rows, skip, range, f)
    }
}
/// Whether a token is the first of a quote's, an item's or a footnote's marks.
fn opens(kind: MarkdownToken, first: u16) -> bool {
    matches!(kind, QuoteMark | ListMark) || kind == LinkMark && first == 91
}
/// How much of a line is marks of quotes, items and footnotes, and space.
fn margin(line: &Line<Markdown>) -> usize {
    line.tokens
        .iter()
        .take_while(|t| {
            let mark = matches!(t.kind, QuoteMark | ListMark | LinkMark | Label | Indent);
            t.width == 0 || mark
        })
        .map(|t| t.width)
        .sum()
}
/// A line's level is a heading's, or what an underline makes the lines above
/// it, plus this for each item or footnote that the line opens.
const ITEMS: usize = 8;
const CLOSES: usize = ITEMS - 1;
// Where branches are in a quote, an item or a footnote. A heading's level is its
// number of `#`, up to 6. Every other block is below them. An item is in its
// list, and a fence's closing line and a diagram's own levels are inside it.
const BLOCK: usize = 7;
const INSIDE: usize = 8;
const ITEM: usize = 8;
/// How much deeper everything in a quote, an item or a footnote is.
const DEEPER: usize = 16;
fn base(state: &State) -> usize {
    DEEPER * state.stack.open().len()
}
/// Which of a line's open quotes, items and footnotes are new.
struct Opened {
    kept: usize,
    new: bool,
    /// Whether any that were open before it no longer are.
    ended: bool,
    /// Whether the first new one is the next item of a list.
    continues: bool,
}
impl Opened {
    fn new(s: &Syntax<MarkdownSyntax>, before: &State, after: &State) -> Self {
        let (before, after) = (before.stack.open(), after.stack.open());
        if after.is_empty() {
            return Self {
                kept: 0,
                new: false,
                ended: !before.is_empty(),
                continues: false,
            };
        }
        // An item or a footnote that looks like the one before it is still new.
        let items = after
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, c)| **c != Container::Quote);
        let limit = match s.level / ITEMS {
            0 => after.len(),
            n => items.take(n).last().map_or(0, |(i, _)| i),
        };
        let kept = before
            .iter()
            .zip(&after[..limit])
            .take_while(|(a, b)| a == b)
            .count();
        let mark = |open: &[Container]| match open.get(kept) {
            Some(Container::Item { mark, .. }) => Some(*mark),
            _ => None,
        };
        Self {
            kept,
            new: kept < after.len(),
            ended: kept < before.len(),
            continues: mark(after).is_some() && mark(before) == mark(after),
        }
    }
    fn first(&self) -> Option<usize> {
        let item = if self.continues { ITEM } else { 0 };
        self.new.then_some(DEEPER * self.kept + BLOCK + item)
    }
    /// Whether the line opens a group for the block it starts.
    fn leaf(&self, s: &Syntax<MarkdownSyntax>) -> bool {
        use MarkdownSyntax::*;
        matches!(s.kind, Heading | SetextHeading | Paragraph | Fence | Html)
    }
}
/// A guest's error with no width is syntax it is missing.
#[cfg(any(feature = "mermaid", feature = "yaml"))]
fn forward(out: &mut TokenSink<MarkdownToken>, kind: MarkdownToken, width: usize) {
    if width == 0 && kind.is_error() {
        out.missing(kind)
    } else {
        out.emit(kind, width)
    }
}
/// A line without its line ending.
fn content(line: &[u16]) -> &[u16] {
    line.strip_suffix(&[13, 10])
        .or_else(|| line.strip_suffix(&[10]))
        .unwrap_or(line)
}
/// `---` alone on its line.
fn delimiter(line: &[u16]) -> bool {
    line.strip_prefix(&[45; 3])
        .is_some_and(|rest| rest.iter().all(|&c| c == 32 || c == 9))
}
impl Lexer for Markdown {
    type Kind = MarkdownToken;
    type State = State;
    fn marks(self, line: &[u16]) -> bool {
        delimiter(content(line))
    }
    fn start(self, first: &[u16], marked: bool) -> State {
        let opens = marked && self.marks(first.strip_prefix(&[0xfeff]).unwrap_or(first));
        State {
            mode: if opens { Mode::Opens } else { Mode::Start },
            ..Default::default()
        }
    }
    #[cfg(feature = "mermaid")]
    fn end(self, state: &State) -> Option<MarkdownToken> {
        match &state.mode {
            Mode::Mermaid(_, guest) => Mermaid.end(guest).map(Guest),
            _ => None,
        }
    }
    fn lex(self, src: &[u16], state: &mut State, out: &mut TokenSink<MarkdownToken>) {
        // A byte order mark takes no column.
        let first = matches!(state.mode, Mode::Start | Mode::Opens);
        let bom = usize::from(first && src.first() == Some(&0xfeff));
        out.emit(Indent, bom);
        let src = &src[bom..];
        let s = content(src);
        match state.mode {
            Mode::Opens => {
                state.mode = OPENED;
                out.emit(Dashes, s.len())
            }
            Mode::Front(_front) if delimiter(s) => {
                #[cfg(feature = "yaml")]
                if let Some(kind) = textify_yaml::Yaml.end(&_front) {
                    out.missing(Yaml(kind))
                }
                state.mode = Mode::Prose;
                out.emit(Dashes, s.len())
            }
            #[cfg(feature = "yaml")]
            Mode::Front(mut yaml) => {
                textify_yaml::Yaml.scan(src, &mut yaml, &mut |k, w| forward(out, Yaml(k), w));
                state.mode = Mode::Front(yaml);
                return;
            }
            #[cfg(not(feature = "yaml"))]
            Mode::Front(()) => out.emit(Code, s.len()),
            _ => {
                #[cfg(feature = "mermaid")]
                let end = self.end(state);
                #[cfg(not(feature = "mermaid"))]
                let end = None;
                let mut at = 0;
                let guest = block::line(s, state, &mut |lead, width| match lead {
                    Lead::Token(kind) => {
                        out.emit(kind, width);
                        at += width
                    }
                    Lead::End => {
                        if let Some(kind) = end {
                            out.missing(kind)
                        }
                    }
                });
                #[cfg(feature = "mermaid")]
                if guest && let Mode::Mermaid(fence, mut guest) = state.mode {
                    Mermaid.scan(&src[at..], &mut guest, |k, w| forward(out, Guest(k), w));
                    state.mode = Mode::Mermaid(fence, guest);
                    return;
                }
                debug_assert!(!guest && at == s.len());
            }
        }
        out.emit(Eol, src.len() - s.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use textify_syntax::Document;
    #[test]
    fn fences_and_feature_selection() {
        let src: Vec<_> = "# Overview\r\n```mermaid\nmindmap\n  a[Text]\n```\nAfter"
            .encode_utf16()
            .collect();
        let d = Document::new(Markdown, &src);
        assert_eq!(d.line(0).unwrap().1.syntax.kind, MarkdownSyntax::Heading);
        #[cfg(feature = "mermaid")]
        assert_eq!(
            d.line(3).unwrap().1.syntax.kind,
            MarkdownSyntax::Guest(MermaidSyntax::Item)
        );
        #[cfg(not(feature = "mermaid"))]
        assert_eq!(d.line(3).unwrap().1.syntax.kind, MarkdownSyntax::Code);
        assert_eq!(d.line(5).unwrap().1.syntax.kind, MarkdownSyntax::Paragraph);
        assert_eq!(
            d.red()
                .leaves()
                .flat_map(|r| r.green().text().unwrap().to_vec())
                .collect::<Vec<_>>(),
            src
        );
    }
}
