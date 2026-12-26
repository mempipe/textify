//! Reads one line: which open quotes and items it continues, which it opens,
//! and what is left.
use crate::{Container, Lead, MarkdownToken::*, Mode, Stack, State};

/// Deeper quotes and items are text. Every line can cost as much as this.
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
/// The character and length of an opening fence.
fn fence(s: &[u16]) -> Option<(u16, usize)> {
    let c = s[0];
    let n = run(s, c);
    (matches!(c, 96 | 126) && n >= 3 && !(c == 96 && s[n..].contains(&96))).then_some((c, n))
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
    let first = digits == 0 || digits == 1 && s[0] == 49;
    Some((width, c as u8, first && !blank(&s[width..])))
}
/// The number of cells in a row, or 0 without a `|`.
pub(crate) fn cells(s: &[u16]) -> u16 {
    let mut count = 0;
    let any = crate::inline::cells(s, &mut |_, _| count += 1);
    if any { count } else { 0 }
}
fn delimiters(s: &[u16]) -> u16 {
    let mut count = 0;
    let mut valid = true;
    if !s.contains(&124) {
        return 0;
    }
    crate::inline::cells(s, &mut |from, to| {
        let cell = &s[from..to];
        let cell = cell.strip_prefix(&[58]).unwrap_or(cell);
        let cell = cell.strip_suffix(&[58]).unwrap_or(cell);
        valid &= !cell.is_empty() && cell.iter().all(|&c| c == 45);
        count += 1
    });
    if valid { count } else { 0 }
}

/// Reads a line outside frontmatter. Returns the rest of a line that is in a
/// diagram, which its own lexer reads.
pub(crate) fn line(s: &[u16], state: &mut State, emit: &mut dyn FnMut(Lead, usize)) -> bool {
    let open = state.stack.open();
    let mut mode = state.mode;
    let mut pos = 0;
    let mut kept = 0;
    for (i, container) in open.iter().enumerate() {
        let n = indent(&s[pos..]);
        let rest = &s[pos + n..];
        match *container {
            Container::Quote if n < 4 && rest.first() == Some(&62) => {
                emit(Lead::Token(Indent), n);
                emit(Lead::Token(QuoteMark), 1);
                pos += n + 1;
                let gap = usize::from(s.get(pos).is_some_and(|&c| space(c)));
                emit(Lead::Token(Indent), gap);
                pos += gap
            }
            Container::Quote => break,
            Container::Item { .. } if rest.is_empty() => {}
            Container::Item { width, .. } => {
                let width = usize::from(width);
                if n < width || mode == Mode::Gone && i + 1 == open.len() {
                    break;
                }
                emit(Lead::Token(Indent), width);
                pos += width
            }
        }
        kept += 1
    }
    let all = kept == open.len();
    if all {
        let n = indent(&s[pos..]);
        let rest = &s[pos + n..];
        let ends = |c, len| n < 4 && run(rest, c) >= len && blank(&rest[run(rest, c)..]);
        match mode {
            Mode::Code { tilde, len } => {
                if ends(if tilde { 126 } else { 96 }, len.into()) {
                    emit(Lead::Token(Indent), n);
                    emit(Lead::Token(EndFence), rest.len());
                    state.mode = Mode::Prose
                } else {
                    emit(Lead::Token(Code), s.len() - pos)
                }
                return false;
            }
            #[cfg(feature = "mermaid")]
            Mode::Mermaid(_) => {
                if ends(96, 3) {
                    emit(Lead::End, 0);
                    emit(Lead::Token(Indent), n);
                    emit(Lead::Token(EndFence), rest.len());
                    state.mode = Mode::Prose;
                    return false;
                }
                return true;
            }
            _ => {}
        }
    } else {
        #[cfg(feature = "mermaid")]
        if let Mode::Mermaid(_) = mode {
            emit(Lead::End, 0)
        }
        if matches!(mode, Mode::Code { .. }) || mode.guest() {
            mode = Mode::Prose
        }
    }
    let mut stack = None;
    let paragraph = matches!(mode, Mode::Paragraph { .. });
    let mut rest;
    let mut n;
    loop {
        n = indent(&s[pos..]);
        rest = &s[pos + n..];
        let opened = stack.is_some();
        let depth = stack.as_ref().map_or(kept, Vec::len);
        if rest.is_empty() || n >= 4 || depth == DEEPEST {
            break;
        }
        let continues = paragraph && all && !opened;
        let container = if rest[0] == 62 {
            emit(Lead::Token(Indent), n);
            emit(Lead::Token(QuoteMark), 1);
            pos += n + 1;
            let gap = usize::from(s.get(pos).is_some_and(|&c| space(c)));
            emit(Lead::Token(Indent), gap);
            pos += gap;
            Container::Quote
        } else if !(rule(rest) || continues && underline(rest))
            && let Some((width, mark, interrupts)) = marker(rest)
            && (interrupts || !continues)
        {
            let after = &rest[width..];
            let gap = match indent(after) {
                g if g == after.len() => 0,
                g @ 1..=4 => g,
                _ => 1,
            };
            emit(Lead::Token(Indent), n);
            emit(Lead::Token(ListMark), width);
            emit(Lead::Token(Indent), gap);
            pos += n + width + gap;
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
    let opened = stack.is_some();
    let paragraph = paragraph && !opened;
    let here = paragraph && all;
    let mut lazy = false;
    let mut give = |kind, width| emit(Lead::Token(kind), width);
    let next = if rest.is_empty() {
        give(Indent, n);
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
        give(Indent, 4);
        give(Indented, s.len() - pos - 4);
        Mode::Prose
    } else if let Some(next) = (n < 4)
        .then(|| {
            if here && underline(rest) {
                give(Indent, n);
                give(Underline, rest.len());
                return Some(Mode::Prose);
            }
            if let Mode::Paragraph { cells } = mode
                && here
                && cells > 0
                && delimiters(rest) == cells
            {
                give(Indent, n);
                give(Delimiters, rest.len());
                return Some(Mode::Table);
            }
            if rule(rest) {
                give(Indent, n);
                give(Rule, rest.len());
                return Some(Mode::Prose);
            }
            if let Some(level) = heading(rest) {
                give(Indent, n);
                give(Hashes, level);
                give(Text, rest.len() - level);
                return Some(Mode::Prose);
            }
            let (c, len) = fence(rest)?;
            give(Indent, n);
            #[cfg(feature = "mermaid")]
            if rest
                .iter()
                .copied()
                .eq(b"```mermaid".iter().map(|&c| u16::from(c)))
            {
                give(MermaidFence, rest.len());
                return Some(Mode::Mermaid(Default::default()));
            }
            give(CodeFence, rest.len());
            Some(Mode::Code {
                tilde: c == 126,
                len: len.min(255) as u8,
            })
        })
        .flatten()
    {
        next
    } else if mode == Mode::Table && all && !opened {
        give(Indent, n);
        give(Cells, rest.len());
        Mode::Table
    } else if paragraph {
        give(Indent, n);
        give(More, rest.len());
        lazy = !all;
        Mode::Paragraph { cells: 0 }
    } else {
        give(Indent, n);
        give(Text, rest.len());
        Mode::Paragraph { cells: cells(rest) }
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
