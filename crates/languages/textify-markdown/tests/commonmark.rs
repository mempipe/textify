//! The official examples of CommonMark and GFM, checked as HTML. The writer
//! here reads only the tree and the text, as an application would. The files in
//! `commonmark/` have a license of their own, which its README names.
use std::{collections::HashMap, ops::Range};
use textify_markdown::{
    Markdown,
    MarkdownSyntax::{self as N, *},
    MarkdownToken as T,
};
use textify_syntax::{Document, ElementKind, Kind};

struct Node {
    kind: ElementKind<Markdown>,
    range: Range<usize>,
    children: Vec<Node>,
}
impl Node {
    fn read(d: &Document<Markdown>) -> Self {
        let mut open: Vec<Self> = vec![];
        fn close(open: &mut Vec<Node>, depth: usize) {
            while open.len() > depth.max(1) {
                let done = open.pop().unwrap();
                open.last_mut().unwrap().children.push(done)
            }
        }
        d.visit_tree(0..d.width(), &mut |kind, range, depth| {
            close(&mut open, depth);
            open.push(Self {
                kind,
                range,
                children: vec![],
            })
        })
        .unwrap();
        close(&mut open, 1);
        open.pop().unwrap()
    }
    fn is(&self, kind: N) -> bool {
        self.kind == Kind::Node(kind)
    }
    fn nodes(&self) -> impl Iterator<Item = &Self> {
        let token = |n: &&Self| !matches!(n.kind, Kind::Token(_));
        self.children.iter().filter(token)
    }
    fn token(&self, kind: T) -> Option<&Self> {
        self.children.iter().find(|n| n.kind == Kind::Token(kind))
    }
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
/// The names of entities that the examples use.
fn entity(s: &str) -> Option<String> {
    let name = s.strip_prefix('&')?.strip_suffix(';')?;
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        };
        let c = char::from_u32(code.unwrap()).filter(|&c| c != '\0');
        return Some(c.unwrap_or('\u{fffd}').into());
    }
    let c = match name {
        "nbsp" => "\u{a0}",
        "amp" => "&",
        "copy" => "©",
        "AElig" => "Æ",
        "Dcaron" => "Ď",
        "frac34" => "¾",
        "HilbertSpace" => "ℋ",
        "DifferentialD" => "ⅆ",
        "ClockwiseContourIntegral" => "∲",
        "ngE" => "≧̸",
        "ouml" => "ö",
        "auml" => "ä",
        "quot" => "\"",
        _ => return None,
    };
    Some(c.into())
}
/// Undo the escapes and entities in an address, a title or an info string.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let next = rest[c.len_utf8()..].chars().next();
        if c == '\\' && next.is_some_and(|c| c.is_ascii_punctuation()) {
            out.push(next.unwrap());
            rest = &rest[2..];
            continue;
        }
        if c == '&'
            && let Some(end) = rest.find(';')
            && let Some(known) = entity(&rest[..=end])
        {
            out += &known;
            rest = &rest[end + 1..];
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..]
    }
    out
}
fn address(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.+!*(),%#@?=;:/,$~'&".contains(&b) {
            out.push(b.into())
        } else {
            out += &format!("%{b:02X}")
        }
    }
    escape(&out).replace('\'', "&#x27;")
}
fn name(label: &str) -> String {
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    label.to_lowercase().replace('ß', "ss")
}
struct Writer<'a> {
    text: &'a [u16],
    /// The address and the title of each definition.
    links: HashMap<String, (String, String)>,
}
impl Writer<'_> {
    fn text(&self, r: Range<usize>) -> String {
        String::from_utf16(&self.text[r]).unwrap()
    }
    /// A title or a label, which can have a token on each line.
    fn whole(&self, n: &Node, kind: T) -> Option<String> {
        let parts = n.children.iter().filter(|c| c.kind == Kind::Token(kind));
        let text: String = parts.map(|c| self.text(c.range.clone())).collect();
        (!text.is_empty()).then_some(text)
    }
    /// How far an element is from the start of its line.
    fn column(&self, at: usize) -> usize {
        self.text[..at]
            .iter()
            .rev()
            .take_while(|&&c| c != 10)
            .count()
    }
    fn target(&self, n: &Node) -> Option<(String, String)> {
        let url = self.text(n.token(T::Url)?.range.clone());
        let url = url.strip_prefix('<').map_or(&*url, |s| &s[..s.len() - 1]);
        let title = self.whole(n, T::Title).map_or(String::new(), |title| {
            let title = &title[1..title.len() - 1];
            format!(" title=\"{}\"", escape(&plain(title)))
        });
        Some((address(&plain(url)), title))
    }
    fn define(&mut self, n: &Node) {
        if n.is(Definition) {
            let label = name(&self.whole(n, T::Label).unwrap());
            let target = self.target(n).unwrap();
            self.links.entry(label).or_insert(target);
        }
        for c in &n.children {
            self.define(c)
        }
    }

    /// The blocks in an element. A heading's section isn't one.
    fn blocks<'n>(&self, n: &'n Node, out: &mut Vec<&'n Node>) {
        for c in n.nodes() {
            if c.kind == Kind::Branch && !c.nodes().next().unwrap().is(Fence) {
                self.blocks(c, out)
            } else {
                out.push(c)
            }
        }
    }
    /// Whether it ends with a blank line, which isn't an empty item's own.
    fn ends_blank(&self, n: &Node) -> bool {
        let mut blocks = vec![];
        self.blocks(n, &mut blocks);
        match blocks.last() {
            Some(last) if last.is(Trivia) => {
                self.text[n.range.start..last.range.start].contains(&10)
            }
            Some(last) if last.is(List) || last.is(OrderedList) || last.is(Item) => {
                self.ends_blank(last)
            }
            _ => false,
        }
    }
    fn loose(&self, list: &Node) -> bool {
        let items: Vec<_> = list.nodes().collect();
        items.iter().enumerate().any(|(i, item)| {
            let mut blocks = vec![];
            self.blocks(item, &mut blocks);
            while blocks.last().is_some_and(|n| n.is(Trivia)) {
                blocks.pop();
            }
            let within = blocks.iter().enumerate().any(|(i, b)| {
                let nested = (b.is(List) || b.is(OrderedList)) && self.ends_blank(b);
                i + 1 < blocks.len()
                    && (nested
                        || b.is(Trivia) && self.text[item.range.start..b.range.start].contains(&10))
            });
            within || i + 1 < items.len() && self.ends_blank(item)
        })
    }
    fn write(&self, n: &Node, tight: bool, out: &mut String) {
        let mut blocks = vec![];
        self.blocks(n, &mut blocks);
        let mut i = 0;
        while let Some(&b) = blocks.get(i) {
            i += 1;
            if !out.is_empty() && !out.ends_with('\n') && !(b.is(Trivia) || b.is(Definition)) {
                out.push('\n')
            }
            let Kind::Node(kind) = b.kind else {
                self.fence(b, out);
                continue;
            };
            match kind {
                Trivia | Definition => {}
                Paragraph if tight => *out += &self.inline(b),
                Paragraph => *out += &format!("<p>{}</p>\n", self.inline(b)),
                Heading => {
                    let level = b.token(T::Hashes).unwrap().range.len();
                    *out += &format!("<h{level}>{}</h{level}>\n", self.inline(b))
                }
                SetextHeading => {
                    let line = self.text(b.token(T::Underline).unwrap().range.clone());
                    let level = if line.starts_with('=') { 1 } else { 2 };
                    *out += &format!("<h{level}>{}</h{level}>\n", self.inline(b))
                }
                Rule => *out += "<hr />\n",
                Quote => {
                    *out += "<blockquote>\n";
                    self.write(b, false, out);
                    *out += "</blockquote>\n"
                }
                List | OrderedList => self.list(b, out),
                Indented => {
                    let from = i - 1;
                    let code = |n: &&&Node| n.is(Indented) || n.is(Trivia);
                    let mut lines: Vec<_> = blocks[from..].iter().take_while(code).collect();
                    while lines.last().is_some_and(|n| n.is(Trivia)) {
                        lines.pop();
                    }
                    i = from + lines.len();
                    let column = self.column(b.range.start);
                    *out += "<pre><code>";
                    for n in lines {
                        let line = if n.is(Trivia) {
                            " ".repeat(self.column(n.range.start).saturating_sub(column))
                        } else {
                            self.text(n.children[0].range.clone())
                        };
                        *out += &escape(&line);
                        out.push('\n')
                    }
                    *out += "</code></pre>\n"
                }
                HtmlBlock => {
                    let mut lines = String::new();
                    for line in b.nodes() {
                        for t in &line.children {
                            lines += &self.text(t.range.clone())
                        }
                    }
                    *out += lines.trim_end_matches('\n');
                    out.push('\n')
                }
                Table => self.table(b, out),
                // Frontmatter isn't shown.
                _ => {}
            }
        }
    }
    fn list(&self, n: &Node, out: &mut String) {
        let ordered = n.is(OrderedList);
        let mark = n.nodes().next().unwrap().token(T::ListMark).unwrap();
        let number = self.text(mark.range.start..mark.range.end - 1);
        *out += &match number.trim_start_matches('0') {
            _ if !ordered => "<ul>\n".into(),
            "1" => "<ol>\n".into(),
            "" => "<ol start=\"0\">\n".into(),
            number => format!("<ol start=\"{number}\">\n"),
        };
        let tight = !self.loose(n);
        for item in n.nodes() {
            let mut inside = String::new();
            self.write(item, tight, &mut inside);
            let mut blocks = vec![];
            self.blocks(item, &mut blocks);
            let first = blocks.iter().find(|n| !n.is(Trivia) && !n.is(Definition));
            let gap = first.is_some_and(|n| !(tight && n.is(Paragraph)));
            *out += if gap { "<li>\n" } else { "<li>" };
            *out += &inside;
            *out += "</li>\n"
        }
        *out += if ordered { "</ol>\n" } else { "</ul>\n" }
    }
    fn fence(&self, n: &Node, out: &mut String) {
        let mut lines = n.nodes();
        let open = lines.next().unwrap();
        let column = self.column(open.range.start);
        let info = open.token(T::Info);
        let info = info.map_or(String::new(), |t| plain(&self.text(t.range.clone())));
        *out += &match info.split_whitespace().next() {
            Some(language) => format!("<pre><code class=\"language-{}\">", escape(language)),
            None => "<pre><code>".into(),
        };
        for line in lines.filter(|n| !n.is(Fence)) {
            let text = self.text(line.range.clone());
            let own = self.column(line.range.start);
            let spaces = text.bytes().take_while(|&b| b == b' ').count();
            *out += &escape(&text[spaces.min(column.saturating_sub(own))..]);
            if !text.ends_with('\n') {
                out.push('\n')
            }
        }
        *out += "</code></pre>\n"
    }
    fn table(&self, n: &Node, out: &mut String) {
        let line = self.text(n.token(T::Delimiters).unwrap().range.clone());
        let columns: Vec<_> = line
            .trim_matches(|c| c == '|' || c == ' ')
            .split('|')
            .map(
                |cell| match (cell.trim().starts_with(':'), cell.trim().ends_with(':')) {
                    (true, true) => " align=\"center\"",
                    (true, false) => " align=\"left\"",
                    (false, true) => " align=\"right\"",
                    _ => "",
                },
            )
            .collect();
        *out += "<table>\n";
        for (i, row) in n.nodes().enumerate() {
            let tag = if row.is(TableHeader) { "th" } else { "td" };
            *out += match i {
                0 => "<thead>\n<tr>\n",
                1 => "<tbody>\n<tr>\n",
                _ => "<tr>\n",
            };
            let mut cells = row.nodes();
            for align in &columns {
                let cell = cells.next().map_or(String::new(), |c| self.inline(c));
                *out += &format!("<{tag}{align}>{cell}</{tag}>\n")
            }
            *out += if i == 0 {
                "</tr>\n</thead>\n"
            } else {
                "</tr>\n"
            }
        }
        *out += if n.nodes().count() > 1 {
            "</tbody>\n</table>\n"
        } else {
            "</table>\n"
        }
    }

    fn inline(&self, n: &Node) -> String {
        let mut out = String::new();
        self.spans(&n.children, &mut out);
        out.trim_end_matches(['\n', ' ', '\t']).into()
    }
    /// The text of some elements, without what starts each line.
    fn source(&self, nodes: &[Node]) -> String {
        let part = |n: &Node| match n.kind {
            Kind::Token(T::QuoteMark | T::Indent) => String::new(),
            Kind::Token(_) => self.text(n.range.clone()),
            _ => self.source(&n.children),
        };
        nodes.iter().map(part).collect()
    }
    fn spans(&self, nodes: &[Node], out: &mut String) {
        for n in nodes {
            let text = self.text(n.range.clone());
            let kind = match n.kind {
                Kind::Node(kind) => kind,
                Kind::Document | Kind::Branch => unreachable!("a branch in a line"),
                Kind::Token(kind) => {
                    match kind {
                        T::Text => *out += &escape(&text),
                        T::Eol => {
                            out.truncate(out.trim_end_matches([' ', '\t']).len());
                            out.push('\n')
                        }
                        T::HardBreak => *out += "<br />",
                        T::Escape => *out += &escape(&text[1..]),
                        T::Entity => *out += &escape(&entity(&text).unwrap_or(text)),
                        T::Html => *out += &text,
                        T::TaskMark => {
                            let checked = if text != "[x]" && text != "[X]" {
                                ""
                            } else {
                                "checked=\"\" "
                            };
                            *out += &format!("<input {checked}disabled=\"\" type=\"checkbox\">")
                        }
                        _ => {}
                    }
                    continue;
                }
            };
            let inside = |tag: &str, out: &mut String| {
                *out += &format!("<{tag}>");
                self.spans(&n.children, out);
                *out += &format!("</{tag}>")
            };
            match kind {
                Emphasis => inside("em", out),
                Strong => inside("strong", out),
                Strikethrough => inside("del", out),
                CodeSpan => {
                    let code = self.source(&n.children[1..n.children.len() - 1]);
                    let code = code.replace('\n', " ").replace("\\|", "|");
                    let strip = code.starts_with(' ') && code.ends_with(' ') && code.trim() != "";
                    let code = if strip {
                        &code[1..code.len() - 1]
                    } else {
                        &code
                    };
                    *out += &format!("<code>{}</code>", escape(code))
                }
                Autolink => {
                    let url = self.text(n.token(T::Url).unwrap().range.clone());
                    let mail = if url.contains(':') { "" } else { "mailto:" };
                    *out += &format!("<a href=\"{mail}{}\">{}</a>", address(&url), escape(&url))
                }
                Link | Image => self.link(n, out),
                WikiLink | Embed | Hashtag | Mention => {
                    *out += &escape(&self.text(n.range.clone()))
                }
                kind => unreachable!("{kind:?} is not in a line"),
            }
        }
    }
    fn link(&self, n: &Node, out: &mut String) {
        // The text is between the first two marks.
        let mark = |n: &Node| n.kind == Kind::Token(T::LinkMark);
        let end = 1 + n.children[1..].iter().position(mark).unwrap();
        let label = self.whole(n, T::Label);
        let label = label.unwrap_or_else(|| self.source(&n.children[1..end]));
        let known = self.links.get(&name(&label)).cloned();
        // `[text]()` has no address, and is a link all the same.
        let direct = n.children[end + 1..]
            .iter()
            .any(|n| self.text(n.range.clone()) == "(");
        let empty = || direct.then(Default::default);
        let mut inside = String::new();
        self.spans(&n.children[1..end], &mut inside);
        let Some((url, title)) = self.target(n).or_else(empty).or(known) else {
            let open = if n.is(Image) { "![" } else { "[" };
            let rest = self.source(&n.children[end..]);
            *out += &format!("{open}{inside}{}", escape(&plain(&rest)));
            return;
        };
        if n.is(Link) {
            *out += &format!("<a href=\"{url}\"{title}>{inside}</a>");
            return;
        }
        // An image shows only the text of what is in it.
        let mut alt = String::new();
        let mut rest = &*inside;
        while let Some(at) = rest.find('<') {
            alt += &rest[..at];
            let tag = &rest[at..=at + rest[at..].find('>').unwrap()];
            if let Some(from) = tag.find("alt=\"") {
                alt += tag[from + 5..].split('"').next().unwrap()
            }
            rest = &rest[at + tag.len()..]
        }
        *out += &format!("<img src=\"{url}\" alt=\"{alt}{rest}\"{title} />")
    }
}
fn html(d: &Document<Markdown>, text: &[u16]) -> String {
    let root = Node::read(d);
    let links = HashMap::new();
    let mut writer = Writer { text, links };
    writer.define(&root);
    let mut out = String::new();
    writer.write(&root, false, &mut out);
    out
}

/// Each example with its number and section, and the extension it is for.
fn examples(spec: &str) -> Vec<(usize, String, String, String)> {
    let mut out = vec![];
    let fence = "`".repeat(32);
    let (mut section, mut number) = ("", 0);
    let mut lines = spec.lines();
    while let Some(line) = lines.next() {
        if let Some(name) = line.strip_prefix('#') {
            section = name.trim_start_matches('#').trim()
        }
        let Some(kind) = line
            .strip_prefix(&*fence)
            .and_then(|s| s.strip_prefix(" example"))
        else {
            continue;
        };
        number += 1;
        let mut part = |end: &str| {
            let lines = lines.by_ref().take_while(|line| *line != end);
            lines
                .map(|line| line.replace('→', "\t") + "\n")
                .collect::<String>()
        };
        let (markdown, html) = (part("."), part(&fence));
        out.push((number, format!("{section}{kind}"), markdown, html))
    }
    out
}
fn check(spec: &str, wanted: fn(&str) -> bool, exceptions: &[(usize, Reason)]) {
    let (mut all, mut passed, mut wrong) = (0, 0, vec![]);
    for (number, section, markdown, expected) in examples(spec) {
        if !wanted(&section) {
            continue;
        }
        all += 1;
        let text: Vec<u16> = markdown.encode_utf16().collect();
        let found = html(&Document::new(Markdown, &text), &text);
        let excepted = exceptions.iter().any(|e| e.0 == number);
        passed += usize::from(found == expected);
        if (found == expected) == excepted {
            wrong.push(format!(
                "{number} {section}\n{markdown:?}\n{expected:?}\n{found:?}"
            ))
        }
    }
    println!("{passed} of {all} pass");
    assert!(all > 0);
    assert!(
        wrong.is_empty(),
        "{} differ from the list:\n{}",
        wrong.len(),
        wrong.join("\n\n")
    )
}
/// Why an example is read differently.
#[derive(Clone, Copy)]
enum Reason {
    /// `[text]` is a link even if nothing defines it, and a link can't hold one.
    AlwaysLink,
    /// `[[text]]` is a wiki link.
    WikiLinks,
    /// A tab is partly the space of an item's or a quote's mark, and all of it
    /// goes there.
    PartOfTab,
    /// A first line of `---` opens frontmatter that a later one closes.
    Frontmatter,
}
use Reason::*;
const COMMONMARK: &str = include_str!("commonmark/commonmark-0.31.2.txt");
const GFM: &str = include_str!("commonmark/gfm-0.29.txt");
#[test]
fn commonmark() {
    let exceptions = [
        (5, PartOfTab),
        (6, PartOfTab),
        (7, PartOfTab),
        (96, Frontmatter),
        (98, Frontmatter),
        (523, AlwaysLink),
        (528, AlwaysLink),
        (559, WikiLinks),
        (569, AlwaysLink),
        (571, AlwaysLink),
    ];
    check(COMMONMARK, |_| true, &exceptions)
}
#[test]
fn gfm() {
    let wanted = |s: &str| {
        ["table", "strikethrough", "disabled"]
            .iter()
            .any(|k| s.ends_with(k))
    };
    check(GFM, wanted, &[])
}
fn all(d: &Document<Markdown>) -> Vec<(ElementKind<Markdown>, Range<usize>, usize)> {
    let mut out = vec![];
    d.visit_tree(0..d.width(), &mut |kind, range, depth| {
        out.push((kind, range, depth))
    });
    out
}
#[test]
fn a_byte_order_mark_only_moves_the_tree() {
    for (number, _, markdown, _) in examples(COMMONMARK) {
        let mut text: Vec<u16> = markdown.encode_utf16().collect();
        let mut moved = all(&Document::new(Markdown, &text));
        for (kind, range, _) in &mut moved {
            *range = range.start + usize::from(*kind != Kind::Document)..range.end + 1
        }
        moved.insert(1, (Kind::Token(T::Indent), 0..1, 1));
        text.insert(0, 0xfeff);
        assert_eq!(all(&Document::new(Markdown, &text)), moved, "{number}")
    }
}
/// Taking out any unit and putting it back gives the same tree as a new parse.
#[test]
fn edited_examples() {
    for (number, _, markdown, _) in examples(COMMONMARK) {
        let text: Vec<u16> = markdown.encode_utf16().collect();
        let d = Document::new(Markdown, &text);
        let whole = all(&d);
        for i in 0..text.len() {
            let cut = d.edit(i..i + 1, &[]).unwrap();
            let mut left = text.clone();
            left.remove(i);
            assert_eq!(
                all(&cut),
                all(&Document::new(Markdown, &left)),
                "{number} without {i}"
            );
            let back = cut.edit(i..i, &text[i..=i]).unwrap();
            assert_eq!(all(&back), whole, "{number} with {i} again")
        }
    }
}
