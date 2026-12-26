//! What is inside a paragraph, a heading or a table, read again each time it
//! is asked for.
use crate::{Markdown, MarkdownSyntax as N, MarkdownToken::*};
use std::ops::Range;
use textify_syntax::{ElementKind, Kind, Line};

type Out = Vec<(ElementKind<Markdown>, Range<usize>)>;

fn space(c: u16) -> bool {
    matches!(c, 9 | 10 | 13 | 32)
}
fn ascii_punctuation(c: u16) -> bool {
    u8::try_from(c).is_ok_and(|c| c.is_ascii_punctuation())
}
fn punctuation(c: u16) -> bool {
    ascii_punctuation(c)
        || matches!(c, 0xa1..=0xbf | 0x2010..=0x2027 | 0x2030..=0x205e | 0x3001..=0x3011)
}
fn white(c: u16) -> bool {
    char::from_u32(c.into()).is_some_and(char::is_whitespace)
}

/// The cells of a table's row, without the space around them. False if nothing
/// divides them.
pub(crate) fn cells(s: &[u16], f: &mut dyn FnMut(usize, usize)) -> bool {
    let trim = |mut a: usize, mut b: usize| {
        while a < b && space(s[a]) {
            a += 1
        }
        while a < b && space(s[b - 1]) {
            b -= 1
        }
        (a, b)
    };
    let (mut from, end) = trim(0, s.len());
    let mut any = false;
    let mut at = from;
    while at < end {
        match s[at] {
            92 => at += 1,
            124 => {
                if any || at > from {
                    let (a, b) = trim(from, at);
                    f(a, b)
                }
                any = true;
                from = at + 1
            }
            _ => {}
        }
        at += 1
    }
    if from < end {
        let (a, b) = trim(from, end);
        f(a, b)
    }
    any
}

#[derive(Clone, Copy)]
struct Run {
    c: u16,
    at: usize,
    len: usize,
    whole: usize,
    opens: bool,
    closes: bool,
}
/// Pair the runs of `*` and `_`. This is CommonMark's rule, with a stack.
fn pair(runs: &[Run], out: &mut Out) {
    let mut open: Vec<Run> = vec![];
    // Below these heights, no run can open for a closer of this sort.
    let mut floor = [0; 12];
    for &(mut run) in runs {
        if run.closes {
            let sort = run.whole % 3 + 3 * usize::from(run.opens) + 6 * usize::from(run.c == 95);
            while run.len > 0 {
                let found = open[floor[sort]..].iter().rposition(|o| {
                    o.c == run.c
                        && !((o.closes || run.opens)
                            && (o.whole + run.whole).is_multiple_of(3)
                            && !(o.whole.is_multiple_of(3) && run.whole.is_multiple_of(3)))
                });
                let Some(found) = found.map(|i| i + floor[sort]) else {
                    floor[sort] = open.len();
                    break;
                };
                open.truncate(found + 1);
                let o = open.last_mut().unwrap();
                let n = if o.len >= 2 && run.len >= 2 { 2 } else { 1 };
                o.len -= n;
                let from = o.at + o.len;
                let kind = if n == 2 { N::Strong } else { N::Emphasis };
                out.push((Kind::Node(kind), from..run.at + n));
                out.push((Kind::Token(EmphasisMark), from..from + n));
                out.push((Kind::Token(EmphasisMark), run.at..run.at + n));
                run.at += n;
                run.len -= n;
                if o.len == 0 {
                    open.pop();
                }
                for f in &mut floor {
                    *f = (*f).min(open.len())
                }
            }
        }
        if run.opens && run.len > 0 {
            open.push(run)
        }
    }
}
/// The end of `(address "title")`, and where the address is.
fn target(s: &[u16], mut at: usize) -> Option<(usize, Range<usize>)> {
    let skip = |mut at: usize| {
        while s.get(at).is_some_and(|&c| space(c)) {
            at += 1
        }
        at
    };
    if s.get(at) != Some(&40) {
        return None;
    }
    at = skip(at + 1);
    let from = at;
    if s.get(at) == Some(&60) {
        loop {
            at += 1;
            match s.get(at)? {
                62 => break,
                10 | 60 => return None,
                92 => at += 1,
                _ => {}
            }
        }
        at += 1
    } else {
        let mut depth = 0;
        while let Some(&c) = s.get(at) {
            match c {
                _ if c <= 32 => break,
                40 if depth == 32 => return None,
                40 => depth += 1,
                41 if depth == 0 => break,
                41 => depth -= 1,
                92 if s.get(at + 1).is_some_and(|&c| ascii_punctuation(c)) => at += 1,
                _ => {}
            }
            at += 1
        }
        if depth > 0 {
            return None;
        }
    }
    let address = from..at;
    let gap = skip(at);
    if gap > at
        && let Some(&open) = s.get(gap)
        && matches!(open, 34 | 39 | 40)
    {
        let close = if open == 40 { 41 } else { open };
        at = gap + 1;
        loop {
            match *s.get(at)? {
                c if c == close => break,
                92 => at += 1,
                _ => {}
            }
            at += 1
        }
        at += 1
    }
    at = skip(at);
    (s.get(at) == Some(&41)).then_some((at + 1, address))
}
/// The inline syntax of a text, in no order.
fn scan(s: &[u16], out: &mut Out) {
    let mut runs: Vec<Run> = vec![];
    // Where each `[` is, whether it is an image's, and the runs before it.
    let mut brackets: Vec<(usize, bool, usize)> = vec![];
    // A link can't hold another, so a `[` before one is only text.
    let mut dead = 0;
    // The last run of backticks of each length, up to 63.
    let mut ticks: Option<[usize; 64]> = None;
    let mut at = 0;
    while at < s.len() {
        let c = s[at];
        let from = at;
        at += 1;
        match c {
            92 if s.get(at).is_some_and(|&c| ascii_punctuation(c)) => {
                at += 1;
                out.push((Kind::Token(Escape), from..at))
            }
            96 => {
                while s.get(at) == Some(&96) {
                    at += 1
                }
                let n = at - from;
                let last = ticks.get_or_insert_with(|| {
                    let mut last = [0; 64];
                    let mut i = from;
                    while i < s.len() {
                        let n = s[i..].iter().take_while(|&&c| c == 96).count();
                        if (1..64).contains(&n) {
                            last[n] = i
                        }
                        i += n.max(1)
                    }
                    last
                });
                if n < 64 && last[n] > from {
                    let mut i = at;
                    while i < s.len() {
                        let m = s[i..].iter().take_while(|&&c| c == 96).count();
                        if m == n {
                            break;
                        }
                        i += m.max(1)
                    }
                    out.push((Kind::Node(N::CodeSpan), from..i + n));
                    out.push((Kind::Token(CodeMark), from..at));
                    out.push((Kind::Token(CodeMark), i..i + n));
                    at = i + n
                }
            }
            42 | 95 => {
                while s.get(at) == Some(&c) {
                    at += 1
                }
                let before = from.checked_sub(1).map_or(32, |i| s[i]);
                let after = s.get(at).copied().unwrap_or(32);
                let left =
                    !white(after) && (!punctuation(after) || white(before) || punctuation(before));
                let right =
                    !white(before) && (!punctuation(before) || white(after) || punctuation(after));
                runs.push(Run {
                    c,
                    at: from,
                    len: at - from,
                    whole: at - from,
                    opens: left && (c == 42 || !right || punctuation(before)),
                    closes: right && (c == 42 || !left || punctuation(after)),
                })
            }
            33 if s.get(at) == Some(&91) => {
                at += 1;
                brackets.push((from, true, runs.len()))
            }
            91 => brackets.push((from, false, runs.len())),
            93 => {
                let Some((start, image, below)) = brackets.pop() else {
                    continue;
                };
                if !image && brackets.len() < dead {
                    dead = brackets.len();
                    continue;
                }
                let Some((end, address)) = target(s, at) else {
                    dead = dead.min(brackets.len());
                    continue;
                };
                pair(&runs[below..], out);
                runs.truncate(below);
                let open = start + 1 + usize::from(image);
                let kind = if image { N::Image } else { N::Link };
                out.push((Kind::Node(kind), start..end));
                out.push((Kind::Token(LinkMark), start..open));
                out.push((Kind::Token(LinkMark), from..at));
                out.push((Kind::Token(LinkMark), at..at + 1));
                if !address.is_empty() {
                    out.push((Kind::Token(Url), address))
                }
                out.push((Kind::Token(LinkMark), end - 1..end));
                at = end;
                dead = if image {
                    dead.min(brackets.len())
                } else {
                    brackets.len()
                }
            }
            _ => {}
        }
    }
    pair(&runs, out)
}

/// Text that is in pieces, because each line can start with marks.
#[derive(Default)]
struct Content {
    text: Vec<u16>,
    /// Where each piece starts, here and in the document.
    pieces: Vec<(usize, usize)>,
}
impl Content {
    fn add(&mut self, at: usize, text: &[u16]) {
        self.pieces.push((self.text.len(), at));
        self.text.extend_from_slice(text)
    }
    fn place(&self, at: usize) -> usize {
        let i = self.pieces.partition_point(|p| p.0 <= at) - 1;
        at - self.pieces[i].0 + self.pieces[i].1
    }
    fn read(&self, out: &mut Out) {
        let mut found = vec![];
        scan(&self.text, &mut found);
        out.extend(found.into_iter().map(|(kind, r)| {
            // An end belongs to the piece before it.
            (kind, self.place(r.start)..self.place(r.end - 1) + 1)
        }))
    }
}
pub(crate) fn inside(
    rows: &[(usize, &Line<Markdown>)],
    skip: usize,
    f: &mut dyn FnMut(ElementKind<Markdown>, Range<usize>, usize),
) -> bool {
    let table = match rows[0].1.syntax.kind {
        N::Heading | N::Paragraph | N::SetextHeading => false,
        N::Table => true,
        _ => return false,
    };
    let mut out = vec![];
    let mut content = Content::default();
    for (i, &(start, row)) in rows.iter().enumerate() {
        let mut at = start;
        for t in row.tokens.iter() {
            let r = at..at + t.width;
            at = r.end;
            if i == 0 && r.start < start + skip {
                continue;
            }
            let text = &row.source[r.start - start..r.end - start];
            match t.kind {
                Indent => {}
                Text | More | Cells if table => {
                    let kind = if i == 0 { N::TableHeader } else { N::TableRow };
                    out.push((Kind::Node(kind), r.clone()));
                    cells(text, &mut |a, b| {
                        if a < b {
                            out.push((Kind::Node(N::Cell), r.start + a..r.start + b));
                            let mut cell = Content::default();
                            cell.add(r.start + a, &text[a..b]);
                            cell.read(&mut out)
                        }
                    });
                }
                Text | More => content.add(r.start, text),
                Eol if i + 1 < rows.len() => content.add(r.start, text),
                Eol => {}
                kind => out.push((Kind::Token(kind), r)),
            }
        }
    }
    if !table && !content.text.is_empty() {
        content.read(&mut out)
    }
    out.sort_unstable_by_key(|(_, r)| (r.start, std::cmp::Reverse(r.end)));
    let mut open: Vec<usize> = vec![];
    for (kind, r) in out {
        while open.last().is_some_and(|&end| end <= r.start) {
            open.pop();
        }
        let depth = open.len();
        if let Kind::Node(_) = kind {
            open.push(r.end)
        }
        f(kind, r, depth)
    }
    true
}
