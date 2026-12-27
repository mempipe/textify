//! Reads one line: which open quotes, items and footnotes it continues, which it
//! opens, and what is left.
use crate::{Container, Lead, MarkdownToken::*, Mode, Stack, State, inline};

/// Deeper quotes, items and footnotes are text. Every line can cost as much as this.
pub(crate) const DEEPEST: usize = 64;

fn space(c: u16) -> bool {
    c == 32 || c == 9
}
fn indent(s: &[u16]) -> usize {
    s.iter().take_while(|&&c| space(c)).count()
}
fn run(s: &[u16], c: u16) -> usize {
    s.iter().take_while(|&&x| x == c).count()
}
fn blank(s: &[u16]) -> bool {
    s.iter().all(|&c| space(c))
}
/// A number of `#` from 1 to 6, before a space or the end.
fn heading(s: &[u16]) -> Option<usize> {
    let n = run(s, 35);
    ((1..=6).contains(&n) && s.get(n).is_none_or(|&c| space(c))).then_some(n)
}
fn rule(s: &[u16]) -> bool {
    let c = s[0];
    matches!(c, 42 | 45 | 95)
        && s.iter().all(|&x| x == c || space(x))
        && s.iter().filter(|&&x| x == c).count() >= 3
}
fn underline(s: &[u16]) -> bool {
    matches!(s[0], 45 | 61) && blank(&s[run(s, s[0])..])
}
/// The marks that open a fence, as [`Mode::Code`] keeps them, and their width.
fn fence(s: &[u16]) -> Option<(i16, usize)> {
    let c = s[0];
    let n = run(s, c);
    if !matches!(c, 96 | 126) || n < 3 || c == 96 && s[n..].contains(&96) {
        return None;
    }
    let marks = i16::try_from(n).unwrap_or(i16::MAX);
    Some((if c == 126 { -marks } else { marks }, n))
}
/// Whether a line closes that fence, with the same mark at least as many times.
fn closes(s: &[u16], fence: i16) -> bool {
    let n = run(s, if fence < 0 { 126 } else { 96 });
    n >= fence.unsigned_abs().into() && blank(&s[n..])
}
/// Whether what follows a fence's marks names Mermaid.
#[cfg(feature = "mermaid")]
fn mermaid(info: &[u16]) -> bool {
    // `mermaid`
    const NAME: &[u16] = &[109, 101, 114, 109, 97, 105, 100];
    info.strip_prefix(NAME)
        .is_some_and(|rest| rest.first().is_none_or(|&c| space(c)))
}
/// The width of a list marker, what it is, and whether it can end a paragraph.
fn marker(s: &[u16]) -> Option<(usize, u8, bool)> {
    let digits = s.iter().take_while(|c| (48..58).contains(*c)).count();
    let c = *s.get(digits)?;
    let width = digits + 1;
    let known = match digits {
        0 => matches!(c, 42 | 43 | 45),
        1..=9 => matches!(c, 41 | 46),
        _ => false,
    };
    if !known || s.get(width).is_some_and(|&c| !space(c)) {
        return None;
    }
    // In a paragraph, only a list from 1 can start.
    let first = match s[..digits].split_last() {
        Some((last, zeros)) => *last == 49 && zeros.iter().all(|&c| c == 48),
        None => true,
    };
    Some((width, c as u8, first && !blank(&s[width..])))
}
/// The number of cells in a row, or 0 without a `|`.
fn cells(s: &[u16]) -> u16 {
    let mut count = 0u16;
    let any = inline::cells(s, &mut |_, _, divider| {
        count = count.saturating_add(u16::from(!divider))
    });
    if any { count } else { 0 }
}
fn delimiters(s: &[u16]) -> u16 {
    let mut valid = true;
    inline::cells(s, &mut |from, to, divider| {
        let cell = &s[from..to];
        let cell = cell.strip_prefix(&[58]).unwrap_or(cell);
        let cell = cell.strip_suffix(&[58]).unwrap_or(cell);
        valid &= divider || !cell.is_empty() && cell.iter().all(|&c| c == 45)
    });
    if valid { cells(s) } else { 0 }
}

/// The tags whose block ends only with a closing tag, and those that a block can
/// start with, in the order of the alphabet.
const RAW: [&str; 4] = ["pre", "script", "style", "textarea"];
const TAGS: &str = " address article aside base basefont blockquote body caption center \
    col colgroup dd details dialog dir div dl dt fieldset figcaption figure footer form \
    frame frameset h1 h2 h3 h4 h5 h6 head header hr html iframe legend li link main \
    menu menuitem nav noframes ol optgroup option p param search section summary table \
    tbody td tfoot th thead title tr track ul ";
/// How an HTML block ends.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HtmlEnd {
    /// With a closing tag of one of [`RAW`].
    Raw,
    /// With the end of one of [`inline::LONG`].
    Long(u8),
    /// Before a blank line.
    Blank,
}
impl HtmlEnd {
    fn new(s: &[u16], paragraph: bool) -> Option<Self> {
        if s[0] != 60 {
            return None;
        }
        if let Some(sort) = inline::long(s, 0) {
            return Some(Self::Long(sort as u8));
        }
        let closing = s.get(1) == Some(&47);
        let name: String = s[1 + usize::from(closing)..]
            .iter()
            .take(11)
            .map_while(|&c| u8::try_from(c).ok())
            .take_while(|&c| c.is_ascii_alphanumeric() || c == b'-')
            .map(|c| char::from(c.to_ascii_lowercase()))
            .collect();
        let rest = &s[1 + usize::from(closing) + name.len()..];
        let ends = |c: &u16| space(*c) || *c == 62;
        if !closing && RAW.contains(&&*name) {
            return rest.first().is_none_or(ends).then_some(Self::Raw);
        }
        if TAGS.split_whitespace().any(|tag| tag == name)
            && (rest.first().is_none_or(ends) || rest.starts_with(&[47, 62]))
        {
            return Some(Self::Blank);
        }
        let alone = !paragraph && inline::tag(s, 0).is_some_and(|end| blank(&s[end..]));
        alone.then_some(Self::Blank)
    }
    /// Whether the block's last line is this one.
    fn ends(self, s: &[u16]) -> bool {
        match self {
            Self::Raw => RAW.iter().any(|tag| {
                s.windows(tag.len() + 3).any(|w| {
                    let name = &w[2..w.len() - 1];
                    let same = |(&a, b): (&u16, u8)| a | 32 == b.into();
                    w.starts_with(&[60, 47])
                        && w.ends_with(&[62])
                        && name.iter().zip(tag.bytes()).all(same)
                })
            }),
            Self::Long(sort) => inline::find(s, 0, inline::LONG[sort as usize].1).is_some(),
            Self::Blank => false,
        }
    }
}

/// Where the reader is in a line. A tab goes on to the next multiple of four
/// columns, and a quote, an item or a footnote can take only a part of it. The
/// tab is then a part of that mark's space, and `rest` columns of it are left.
#[derive(Clone, Copy)]
struct Cursor<'a> {
    s: &'a [u16],
    pos: usize,
    col: usize,
    rest: usize,
}
impl<'a> Cursor<'a> {
    /// The columns of space that come next, and the units.
    fn space(&self) -> (usize, usize) {
        let (mut col, mut n) = (self.col, 0);
        for &c in &self.s[self.pos..] {
            match c {
                32 => col += 1,
                9 => col += 4 - col % 4,
                _ => break,
            }
            n += 1
        }
        (col - self.col + self.rest, n)
    }
    /// Take this many columns of space. Gives the number of units.
    fn take(&mut self, mut columns: usize) -> usize {
        let from = self.pos;
        while columns > 0 {
            if self.rest == 0 {
                self.rest = if self.s[self.pos] == 9 {
                    4 - self.col % 4
                } else {
                    1
                };
                self.col += self.rest;
                self.pos += 1
            }
            let n = columns.min(self.rest);
            self.rest -= n;
            columns -= n
        }
        self.pos - from
    }
    fn mark(&mut self, width: usize) {
        self.pos += width;
        self.col += width
    }
    fn left(&self) -> &'a [u16] {
        &self.s[self.pos..]
    }
}

/// Reads a line outside frontmatter. Returns the rest of a line that is in a
/// diagram, which its own lexer reads.
pub(crate) fn line(s: &[u16], state: &mut State, emit: &mut dyn FnMut(Lead, usize)) -> bool {
    let open = state.stack.open();
    let mut mode = state.mode;
    let mut at = Cursor {
        s,
        pos: 0,
        col: 0,
        rest: 0,
    };
    let quote = |at: &mut Cursor, n, emit: &mut dyn FnMut(Lead, usize)| {
        emit(Lead::Token(Indent), at.take(n));
        emit(Lead::Token(QuoteMark), 1);
        at.mark(1);
        let gap = at.space().0.min(1);
        emit(Lead::Token(Indent), at.take(gap))
    };
    let mut kept = 0;
    for (i, container) in open.iter().enumerate() {
        let (n, units) = at.space();
        let rest = &at.left()[units..];
        match *container {
            Container::Quote if n < 4 && rest.first() == Some(&62) => quote(&mut at, n, emit),
            Container::Quote => break,
            Container::Item { .. } | Container::Footnote if rest.is_empty() => {}
            Container::Footnote if n < 4 => break,
            Container::Footnote => emit(Lead::Token(Indent), at.take(4)),
            Container::Item { width, .. } => {
                let width = usize::from(width);
                if n < width || mode == Mode::Gone && i + 1 == open.len() {
                    break;
                }
                emit(Lead::Token(Indent), at.take(width))
            }
        }
        kept += 1
    }
    let all = kept == open.len();
    if all {
        let (n, units) = at.space();
        let rest = &at.left()[units..];
        let ends = |fence| n < 4 && closes(rest, fence);
        match mode {
            Mode::Code(fence) => {
                if ends(fence) {
                    emit(Lead::Token(Indent), units);
                    emit(Lead::Token(EndFence), rest.len());
                    state.mode = Mode::Prose
                } else {
                    emit(Lead::Token(Code), at.left().len())
                }
                return false;
            }
            #[cfg(feature = "mermaid")]
            Mode::Mermaid(fence, _) => {
                if ends(fence.into()) {
                    emit(Lead::End, 0);
                    emit(Lead::Token(Indent), units);
                    emit(Lead::Token(EndFence), rest.len());
                    state.mode = Mode::Prose;
                    return false;
                }
                return true;
            }
            Mode::Html(html) if html != HtmlEnd::Blank || !rest.is_empty() => {
                emit(Lead::Token(Html), at.left().len());
                if html.ends(rest) {
                    state.mode = Mode::Prose
                }
                return false;
            }
            _ => {}
        }
    } else {
        #[cfg(feature = "mermaid")]
        if let Mode::Mermaid(..) = mode {
            emit(Lead::End, 0)
        }
        if matches!(mode, Mode::Code(_) | Mode::Html(_)) || mode.guest() {
            mode = Mode::Prose
        }
    }
    let mut stack = None;
    let paragraph = matches!(mode, Mode::Paragraph { .. });
    let defined = matches!(mode, Mode::Paragraph { defined: true, .. });
    let (mut n, mut units);
    loop {
        (n, units) = at.space();
        let rest = &at.left()[units..];
        let opened = stack.is_some();
        let depth = stack.as_ref().map_or(kept, Vec::len);
        if rest.is_empty() || n >= 4 || depth == DEEPEST {
            break;
        }
        let continues = paragraph && all && !opened;
        let container = if rest[0] == 62 {
            quote(&mut at, n, emit);
            Container::Quote
        } else if let Some(end) = inline::note(rest, 0)
            && rest.get(end) == Some(&58)
        {
            emit(Lead::Token(Indent), at.take(n));
            for (kind, width) in [(LinkMark, 2), (Label, end - 3), (LinkMark, 2)] {
                emit(Lead::Token(kind), width);
                at.mark(width)
            }
            let gap = at.space().0;
            emit(Lead::Token(Indent), at.take(gap));
            Container::Footnote
        } else if !(rule(rest) || continues && !defined && underline(rest))
            && let Some((width, mark, interrupts)) = marker(rest)
            && (interrupts || !continues)
        {
            emit(Lead::Token(Indent), at.take(n));
            emit(Lead::Token(ListMark), width);
            at.mark(width);
            let (gap, units) = at.space();
            let gap = match gap {
                _ if units == at.left().len() => 0,
                1..=4 => gap,
                _ => 1,
            };
            emit(Lead::Token(Indent), at.take(gap));
            Container::Item {
                mark,
                width: (n + width + gap.max(1)) as u8,
            }
        } else {
            break;
        };
        stack
            .get_or_insert_with(|| open[..kept].to_vec())
            .push(container)
    }
    let rest = &at.left()[units..];
    let opened = stack.is_some();
    let paragraph = paragraph && !opened;
    let here = paragraph && all;
    let mut lazy = false;
    let mut give = |kind, width| emit(Lead::Token(kind), width);
    let next = if rest.is_empty() {
        give(Indent, units);
        match mode {
            _ if opened
                && matches!(stack.as_ref().unwrap().last(), Some(Container::Item { .. })) =>
            {
                Mode::Empty
            }
            Mode::Empty | Mode::Gone if all && !opened => Mode::Gone,
            _ => Mode::Prose,
        }
    } else if n >= 4 && !paragraph {
        give(Indent, at.take(4));
        give(Indented, at.left().len());
        Mode::Prose
    } else if let Some(next) = (n < 4)
        .then(|| {
            if here && !defined && underline(rest) {
                give(Indent, units);
                give(Underline, rest.len());
                return Some(Mode::Prose);
            }
            if let Mode::Paragraph { cells, .. } = mode
                && here
                && let cells = u16::from_ne_bytes(cells)
                && cells > 0
                && delimiters(rest) == cells
            {
                give(Indent, units);
                give(Delimiters, rest.len());
                return Some(Mode::Table);
            }
            if rule(rest) {
                give(Indent, units);
                give(Rule, rest.len());
                return Some(Mode::Prose);
            }
            if let Some(level) = heading(rest) {
                give(Indent, units);
                give(Hashes, level);
                let gap = indent(&rest[level..]);
                give(Indent, gap);
                give(Text, rest.len() - level - gap);
                return Some(Mode::Prose);
            }
            if let Some(html) = HtmlEnd::new(rest, paragraph) {
                // The space before it is part of the HTML.
                give(Html, at.left().len());
                let ends = html.ends(rest);
                return Some(if ends { Mode::Prose } else { Mode::Html(html) });
            }
            let (fence, len) = fence(rest)?;
            give(Indent, units);
            give(CodeFence, len);
            let info = &rest[len..];
            let gap = indent(info);
            give(Indent, gap);
            give(Info, info.len() - gap);
            #[cfg(feature = "mermaid")]
            if mermaid(&info[gap..])
                && let Ok(fence) = fence.try_into()
            {
                return Some(Mode::Mermaid(fence, Default::default()));
            }
            Some(Mode::Code(fence))
        })
        .flatten()
    {
        next
    } else if mode == Mode::Table && all && !opened {
        give(Indent, units);
        give(Cells, rest.len());
        Mode::Table
    } else if paragraph {
        give(Indent, units);
        give(More, rest.len());
        lazy = !all;
        Mode::Paragraph {
            cells: if all { cells(rest) } else { 0 }.to_ne_bytes(),
            defined: defined && inline::defines(rest),
        }
    } else {
        give(Indent, units);
        give(Text, rest.len());
        Mode::Paragraph {
            cells: cells(rest).to_ne_bytes(),
            defined: inline::defines(rest),
        }
    };
    state.mode = next;
    if !lazy {
        match stack {
            Some(stack) if stack != open => state.stack = Stack::new(&stack),
            None if !all => state.stack = Stack::new(&open[..kept]),
            _ => {}
        }
    }
    false
}
