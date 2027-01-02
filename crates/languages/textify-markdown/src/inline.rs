//! The blocks in some lines of text and the inline syntax in them, read again
//! each time they are asked for.
use crate::{
    Container, Extensions, Markdown, MarkdownSyntax as N, MarkdownToken as T,
    MarkdownToken::*,
    Mode, Opened,
    punctuation::{emoji, punctuation},
};
use std::ops::Range;
use textify_syntax::{ElementKind, Kind, Line};

type Out = Vec<(ElementKind<Markdown>, Range<usize>)>;
fn mark(out: &mut Out, kind: T, r: Range<usize>) {
    if !r.is_empty() {
        out.push((Kind::Token(kind), r))
    }
}

fn space(c: u16) -> bool {
    matches!(c, 9 | 10 | 13 | 32)
}
/// White space of any script.
fn white(c: u16) -> bool {
    char::from_u32(c.into()).is_some_and(char::is_whitespace)
}
fn ascii_punctuation(c: u16) -> bool {
    u8::try_from(c).is_ok_and(|c| c.is_ascii_punctuation())
}
/// Whether what is beside a mark is white space or punctuation. The start and
/// end of the text count as space.
fn beside(c: Option<Result<char, std::char::DecodeUtf16Error>>) -> (bool, bool) {
    match c {
        None => (true, false),
        Some(Ok(c)) => (c.is_whitespace(), punctuation(c)),
        Some(Err(_)) => (false, false),
    }
}
/// The character that ends before an offset.
fn before(s: &[u16], at: usize) -> Option<Result<char, std::char::DecodeUtf16Error>> {
    match &s[at.saturating_sub(2)..at] {
        [.., last] if !(0xdc00..0xe000).contains(last) => char::decode_utf16([*last]).next(),
        near => char::decode_utf16(near.iter().copied()).last(),
    }
}
fn skip(s: &[u16], mut at: usize) -> usize {
    while s.get(at).is_some_and(|&c| space(c)) {
        at += 1
    }
    at
}
/// Where a text next is, from an offset.
pub(crate) fn find(s: &[u16], from: usize, text: &[u8]) -> Option<usize> {
    let same = |w: &[u16]| w.iter().zip(text).all(|(&a, &b)| a == b.into());
    s.get(from..)?
        .windows(text.len())
        .position(same)
        .map(|i| from + i)
}

/// A table row's cells, without the space around them, and the `|` between them,
/// which `f` is told apart. False if there is no `|`.
pub(crate) fn cells(s: &[u16], f: &mut dyn FnMut(usize, usize, bool)) -> bool {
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
                if any || from < at {
                    let (a, b) = trim(from, at);
                    f(a, b, false)
                }
                f(at, at + 1, true);
                any = true;
                from = at + 1
            }
            _ => {}
        }
        at += 1
    }
    if from < end {
        let (a, b) = trim(from, end);
        f(a, b, false)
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
impl Run {
    fn pairs(&self, close: &Self) -> bool {
        if self.c != close.c {
            return false;
        }
        if self.c == 126 {
            return self.len == close.len;
        }
        !((self.closes || close.opens)
            && (self.whole + close.whole).is_multiple_of(3)
            && !(self.whole.is_multiple_of(3) && close.whole.is_multiple_of(3)))
    }
}
/// Pair the runs of `*`, `_` and `~`. This is CommonMark's rule, with a stack.
fn pair(runs: &[Run], out: &mut Out) {
    let mut open: Vec<Run> = vec![];
    // Below these heights, no run can open for a closer of this sort.
    let mut floor = [0; 14];
    for &(mut run) in runs {
        if run.closes {
            let sort = match run.c {
                126 => 11 + run.whole,
                c => run.whole % 3 + 3 * usize::from(run.opens) + 6 * usize::from(c == 95),
            };
            while run.len > 0 {
                let found = open[floor[sort]..].iter().rposition(|o| o.pairs(&run));
                let Some(found) = found.map(|i| i + floor[sort]) else {
                    floor[sort] = open.len();
                    break;
                };
                open.truncate(found + 1);
                let o = open.last_mut().unwrap();
                let (n, kind, token) = match run.c {
                    126 => (run.len, N::Strikethrough, StrikeMark),
                    _ if o.len >= 2 && run.len >= 2 => (2, N::Strong, EmphasisMark),
                    _ => (1, N::Emphasis, EmphasisMark),
                };
                o.len -= n;
                let from = o.at + o.len;
                out.push((Kind::Node(kind), from..run.at + n));
                mark(out, token, from..from + n);
                mark(out, token, run.at..run.at + n);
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

/// The end of `<an address>`, or of one without those marks, which can be empty.
fn address(s: &[u16], mut at: usize) -> Option<usize> {
    if s.get(at) == Some(&60) {
        loop {
            at += 1;
            match s.get(at)? {
                62 => return Some(at + 1),
                10 | 60 => return None,
                92 if s.get(at + 1).is_some_and(|&c| ascii_punctuation(c)) => at += 1,
                _ => {}
            }
        }
    }
    let mut depth = 0;
    while let Some(&c) = s.get(at) {
        match c {
            _ if c <= 32 || c == 127 => break,
            40 if depth == 32 => return None,
            40 => depth += 1,
            41 if depth == 0 => break,
            41 => depth -= 1,
            92 if s.get(at + 1).is_some_and(|&c| ascii_punctuation(c)) => at += 1,
            _ => {}
        }
        at += 1
    }
    (depth == 0).then_some(at)
}
/// The end of `"a title"`, `'a title'` or `(a title)`.
fn title(s: &[u16], mut at: usize) -> Option<usize> {
    let open = *s.get(at)?;
    let close = match open {
        34 | 39 => open,
        40 => 41,
        _ => return None,
    };
    loop {
        at += 1;
        match *s.get(at)? {
            c if c == close => return Some(at + 1),
            40 if open == 40 => return None,
            92 => at += 1,
            _ => {}
        }
    }
}
/// The end of `[a label]`. It has some text, and no other brackets.
fn label(s: &[u16], from: usize) -> Option<usize> {
    if s.get(from) != Some(&91) {
        return None;
    }
    let mut any = false;
    let mut at = from + 1;
    while at < from + 1001 {
        match *s.get(at)? {
            93 => return any.then_some(at + 1),
            91 => return None,
            92 => {
                any = true;
                at += 1
            }
            c => any |= !space(c),
        }
        at += 1
    }
    None
}
/// The end of `[^label]`. The label has some text, and no space or brackets.
pub(crate) fn note(s: &[u16], from: usize) -> Option<usize> {
    if s.get(from..from + 2) != Some(&[91, 94]) {
        return None;
    }
    let start = from + 2;
    let ends = |&c: &u16| space(c) || matches!(c, 91 | 93);
    let end = start + s[start..].iter().position(ends)?;
    (end > start && s[end] == 93 && s[end - 1] != 92).then_some(end + 1)
}
/// What follows a link's text: `(address "title")`, or a label. Gives its end.
fn target(s: &[u16], from: usize, out: &mut Out) -> Option<usize> {
    if let Some(end) = label(s, from).filter(|_| note(s, from).is_none()) {
        mark(out, LinkMark, from..from + 1);
        mark(out, Label, from + 1..end - 1);
        mark(out, LinkMark, end - 1..end);
        return Some(end);
    }
    if s.get(from..from + 2) == Some(&[91, 93]) {
        mark(out, LinkMark, from..from + 2);
        return Some(from + 2);
    }
    if s.get(from) != Some(&40) {
        return None;
    }
    let start = skip(s, from + 1);
    let to = address(s, start)?;
    let mut at = skip(s, to);
    let mut named = at..at;
    if at > to
        && let Some(end) = title(s, at)
    {
        named = at..end;
        at = skip(s, end)
    }
    if s.get(at) != Some(&41) {
        return None;
    }
    mark(out, LinkMark, from..from + 1);
    mark(out, Url, start..to);
    mark(out, Title, named);
    mark(out, LinkMark, at..at + 1);
    Some(at + 1)
}
/// The end of `[[a wiki link]]`. It is on one line, and can hold single brackets.
fn wiki(s: &[u16], from: usize) -> Option<usize> {
    if s.get(from..from + 2) != Some(&[91, 91]) {
        return None;
    }
    let mut at = from + 2;
    loop {
        match s.get(at..at + 2)? {
            [93, 93] if at > from + 2 => return Some(at + 2),
            [91, 91] | [10, _] => return None,
            _ => at += 1,
        }
    }
}
/// The parts of `target#fragment|alias`. The alias is left as text.
fn page(s: &[u16], r: Range<usize>, out: &mut Out) {
    let find = |c, to| (r.start..to).find(|&i| s[i] == c);
    let bar = find(124, r.end);
    let mut end = bar.unwrap_or(r.end);
    if let Some(bar) = bar {
        // In a table, only `\|` doesn't end the cell.
        if s[r.start..bar].last() == Some(&92) {
            end -= 1
        }
        mark(out, LinkMark, end..bar + 1)
    }
    let hash = find(35, end).unwrap_or(end);
    let named = end.min(hash + 1);
    mark(out, Target, r.start..hash);
    mark(out, LinkMark, hash..named);
    mark(out, Fragment, named..end)
}
/// The end of a definition, with its line break: `[label]: address "title"`.
fn definition(s: &[u16], from: usize, out: &mut Out) -> Option<usize> {
    let named = label(s, from)?;
    if s.get(named) != Some(&58) {
        return None;
    }
    let start = skip(s, named + 1);
    let to = address(s, start).filter(|&to| to > start)?;
    // The end of the line, if only spaces come before it.
    let line = |mut at: usize| {
        while s.get(at).is_some_and(|&c| c != 10 && space(c)) {
            at += 1
        }
        match s.get(at) {
            Some(10) => Some(at + 1),
            None => Some(at),
            _ => None,
        }
    };
    let at = skip(s, to);
    let titled = (at > to)
        .then(|| title(s, at))
        .flatten()
        .and_then(|end| Some((at..end, line(end)?)));
    let (titled, end) = match titled {
        Some((r, end)) => (r, end),
        None => (at..at, line(to)?),
    };
    out.push((Kind::Node(N::Definition), from..end));
    mark(out, LinkMark, from..from + 1);
    mark(out, Label, from + 1..named - 1);
    mark(out, LinkMark, named - 1..named + 1);
    mark(out, Url, start..to);
    mark(out, Title, titled);
    Some(end)
}
/// Whether a line is a whole definition.
pub(crate) fn defines(s: &[u16]) -> bool {
    definition(s, 0, &mut vec![]) == Some(s.len())
}

fn alphanumeric(c: u16) -> bool {
    u8::try_from(c).is_ok_and(|c| c.is_ascii_alphanumeric())
}
fn alphabetic(c: u16) -> bool {
    u8::try_from(c).is_ok_and(|c| c.is_ascii_alphabetic())
}
/// The end of `<https://an.address>` or `<name@an.address>`.
fn autolink(s: &[u16], from: usize) -> Option<usize> {
    let mut at = from + 1;
    let scheme = |c| alphanumeric(c) || matches!(c, 43 | 45 | 46);
    while s.get(at).is_some_and(|&c| scheme(c)) {
        at += 1
    }
    if s.get(at) == Some(&58) && (3..=33).contains(&(at - from)) && alphabetic(s[from + 1]) {
        loop {
            match *s.get(at)? {
                62 => return Some(at + 1),
                60 | ..=32 | 127 => return None,
                _ => at += 1,
            }
        }
    }
    // Most of what can be in a name are the characters of ".!#$%&'*+/=?^_`{|}~-".
    let name = |c| {
        alphanumeric(c) || ascii_punctuation(c) && !b"\"(),:;<>@[\\]".iter().any(|&x| c == x.into())
    };
    at = from + 1;
    while s.get(at).is_some_and(|&c| name(c)) {
        at += 1
    }
    if at == from + 1 || s.get(at) != Some(&64) {
        return None;
    }
    loop {
        at += 1;
        let part = at;
        while s.get(at).is_some_and(|&c| alphanumeric(c) || c == 45) {
            at += 1
        }
        if !(1..=63).contains(&(at - part)) || s[part] == 45 || s[at - 1] == 45 {
            return None;
        }
        match s.get(at)? {
            46 => {}
            62 => return Some(at + 1),
            _ => return None,
        }
    }
}
/// The end of an HTML tag, such as `<a href="b">` or `</a>`.
pub(crate) fn tag(s: &[u16], from: usize) -> Option<usize> {
    let closing = s.get(from + 1) == Some(&47);
    let mut at = from + 1 + usize::from(closing);
    if !s.get(at).is_some_and(|&c| alphabetic(c)) {
        return None;
    }
    while s.get(at).is_some_and(|&c| alphanumeric(c) || c == 45) {
        at += 1
    }
    loop {
        let gap = skip(s, at);
        match *s.get(gap)? {
            62 => return Some(gap + 1),
            47 if !closing => return (s.get(gap + 1) == Some(&62)).then_some(gap + 2),
            c if !closing && gap > at && (alphabetic(c) || matches!(c, 58 | 95)) => at = gap,
            _ => return None,
        }
        while s
            .get(at)
            .is_some_and(|&c| alphanumeric(c) || matches!(c, 45 | 46 | 58 | 95))
        {
            at += 1
        }
        let equals = skip(s, at);
        if s.get(equals) != Some(&61) {
            continue;
        }
        at = skip(s, equals + 1);
        let open = *s.get(at)?;
        if matches!(open, 34 | 39) {
            at = at + 2 + s[at + 1..].iter().position(|&c| c == open)?
        } else {
            let start = at;
            let ends = |c| space(c) || matches!(c, 34 | 39 | 60 | 61 | 62 | 96);
            while s.get(at).is_some_and(|&c| !ends(c)) {
                at += 1
            }
            if at == start {
                return None;
            }
        }
    }
}
/// The four sorts of HTML that end only with a text of their own: how each
/// starts, and how it ends.
pub(crate) const LONG: [(&[u8], &[u8]); 4] = [
    (b"<!--", b"-->"),
    (b"<?", b"?>"),
    (b"<![CDATA[", b"]]>"),
    (b"<!", b">"),
];
/// Which of those starts at an offset.
pub(crate) fn long(s: &[u16], from: usize) -> Option<usize> {
    LONG.iter().position(|(open, _)| {
        let starts = open
            .iter()
            .enumerate()
            .all(|(i, &c)| s.get(from + i) == Some(&c.into()));
        starts
            && (open.len() != 2 || open[1] == 63 || s.get(from + 2).is_some_and(|&c| alphabetic(c)))
    })
}
/// The end of `&name;`, `&#1;` or `&#x1;`. Any name will do.
fn entity(s: &[u16], from: usize) -> Option<usize> {
    let rest = &s[from + 1..];
    let count = |s: &[u16], f: fn(&u8) -> bool| {
        s.iter()
            .take_while(|&&c| u8::try_from(c).is_ok_and(|c| f(&c)))
            .count()
    };
    let (start, len, most) = match rest {
        [35, 88 | 120, hex @ ..] => (2, count(hex, u8::is_ascii_hexdigit), 6),
        [35, digits @ ..] => (1, count(digits, u8::is_ascii_digit), 7),
        [c, ..] if alphabetic(*c) => (0, count(rest, u8::is_ascii_alphanumeric), 31),
        _ => return None,
    };
    let end = start + len;
    ((1..=most).contains(&len) && rest.get(end) == Some(&59)).then_some(from + end + 2)
}

/// Shows the symbol before it as an emoji, as in `❤️`.
const EMOJI_MARK: u16 = 0xfe0f;
/// Whether a character is a letter, a digit or a mark on one.
fn wordy(c: char) -> bool {
    // Nobody sees these, and some programs put them around a name. The two joiners
    // before U+200E are part of words and emoji.
    let hidden = matches!(
        c,
        '\u{ad}' | '\u{61c}' | '\u{200b}' | '\u{200e}'..='\u{206f}' | '\u{feff}'
    );
    !(hidden || c.is_whitespace() || c.is_control() || punctuation(c))
}
/// The width of a character of a word. Otherwise 0.
fn letter(s: &[u16], at: usize) -> usize {
    match char::decode_utf16(s[at..].iter().copied()).next() {
        Some(Ok(c)) if wordy(c) => c.len_utf16(),
        _ => 0,
    }
}
/// The width of an emoji, or of the first part of one. Otherwise 0.
fn pictured(s: &[u16], at: usize) -> usize {
    match char::decode_utf16(s[at..].iter().copied()).next() {
        Some(Ok(c)) if !c.is_ascii() => {
            let n = c.len_utf16();
            let marked = punctuation(c) && s.get(at + n) == Some(&EMOJI_MARK);
            if marked || emoji(c) { n } else { 0 }
        }
        _ => 0,
    }
}
/// Whether a name can start with the `#` or `@` here. It can't inside a word, a
/// path or an assignment.
fn starts(s: &[u16], from: usize) -> bool {
    // These make one emoji of the `#`.
    if matches!(s.get(from + 1), Some(&(EMOJI_MARK | 0x20e3))) {
        return false;
    }
    let joined = |c: &&u16| matches!(c, 45 | 95);
    let at = from - s[..from].iter().rev().take_while(joined).count();
    match before(s, at) {
        None | Some(Ok('\u{fe0f}' | '\u{20e3}')) => true,
        Some(Ok('/' | '#' | '@' | '&' | '=')) => false,
        Some(Ok(c)) => !wordy(c),
        Some(Err(_)) => false,
    }
}
/// The end of one part of a name: `"in quotes"`, or without them.
fn part(s: &[u16], from: usize) -> Option<usize> {
    let close = match *s.get(from)? {
        34 => 34,
        // Smart quotes on a Mac put a closing one after `#`.
        0x201c | 0x201d => 0x201d,
        _ => return bare(s, from),
    };
    let start = from + 1;
    let mut at = start;
    loop {
        match *s.get(at)? {
            c if c == close => break,
            10 => return None,
            // So that many unfinished ones don't each read to the end of the line.
            0x201c if close == 0x201d => return None,
            92 if s.get(at + 1).is_some_and(|&c| ascii_punctuation(c)) => at += 1,
            _ => {}
        }
        at += 1
    }
    // With white space beside it, a quote belongs to the text around the name.
    let quoted = at > start && !white(s[start]) && !white(s[at - 1]);
    (quoted && letter(s, at + 1) == 0).then_some(at + 1)
}
/// A part without quotes starts with a letter, a digit or an emoji. So the
/// backslash in `#\#` stays Markdown's.
fn bare(s: &[u16], from: usize) -> Option<usize> {
    let (mut at, mut end) = (from, from);
    // Whether the last character is a letter or a digit.
    let mut word = false;
    loop {
        // What only joins two characters isn't the end of a name.
        let join = match s[at..] {
            _ if end == from => 0,
            [45, ..] => 1,
            [92, 32, ..] => 2,
            [92, c, ..] if ascii_punctuation(c) => {
                at += 2;
                end = at;
                word = false;
                continue;
            }
            [46, ..] if at == end && letter(s, at + 1) > 0 => 1,
            // Between two letters it can't be a mark of emphasis.
            [95, ..] if at == end && word => {
                let run = s[at..].iter().take_while(|&&c| c == 95).count();
                if letter(s, at + run) > 0 { run } else { 0 }
            }
            _ => 0,
        };
        if join > 0 {
            at += join;
            continue;
        }
        let n = letter(s, at);
        word = n > 0;
        let n = if word { n } else { pictured(s, at) };
        if n == 0 {
            return (end > from).then_some(end);
        }
        at += n;
        end = at
    }
}
/// What a part of a name says, without its quotes and backslashes.
pub(crate) fn decoded(part: &[u16]) -> impl Iterator<Item = u16> {
    let quoted = matches!(part, [34 | 0x201c | 0x201d, .., _]);
    let inside = if quoted {
        &part[1..part.len() - 1]
    } else {
        part
    };
    let mut rest = inside.iter().copied().peekable();
    std::iter::from_fn(move || {
        let c = rest.next()?;
        if c == 92 {
            rest.next_if(|&c| c == 32 || ascii_punctuation(c))
                .or(Some(c))
        } else {
            Some(c)
        }
    })
}
/// Each `(` from an offset on, with the `)` that closes it on the same line, or 0.
fn parentheses(s: &[u16], from: usize) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize)> = vec![];
    let mut open = vec![];
    let mut at = from;
    while at < s.len() {
        match s[at] {
            10 => open.clear(),
            40 => {
                open.push(found.len());
                found.push((at, 0))
            }
            41 => {
                if let Some(i) = open.pop() {
                    found[i].1 = at
                }
            }
            92 if s.get(at + 1).is_some_and(|&c| ascii_punctuation(c)) => at += 1,
            _ => {}
        }
        at += 1
    }
    found
}
/// The end of `#a/name`, `#a/name(value)`, `@a/name` or `@extension(value)`.
fn named(
    s: &[u16],
    from: usize,
    extensions: Option<&Extensions>,
    pairs: &mut Option<Vec<(usize, usize)>>,
    out: &mut Out,
) -> Option<usize> {
    let found = out.len();
    let mut end = from;
    // After a quote, the one that closes it ends what it quotes, as in `"#" and "@"`.
    let close = match s[..from] {
        [.., 34] => Some(&34),
        [.., 0x201c] => Some(&0x201d),
        _ => None,
    };
    while (end == from || s.get(end) == Some(&47))
        && (close.is_none() || s.get(end + 1) != close)
        && let Some(next) = part(s, end + 1)
    {
        mark(out, NameMark, end..end + 1);
        mark(out, Name, end + 1..next);
        end = next
    }
    if end == from {
        return None;
    }
    // `@2.50` is an amount.
    let number = |c| matches!(c, Ok(c) if matches!(c, '/' | '.') || char::is_numeric(c));
    if s[from] == 64 && char::decode_utf16(s[from + 1..end].iter().copied()).all(number) {
        out.truncate(found);
        return None;
    }
    let mut kind = if s[from] == 35 {
        N::Hashtag
    } else {
        N::Mention
    };
    if s.get(end) == Some(&40) {
        let known = |names: &Extensions| {
            let parts = out[found..].iter().filter(|e| e.0 == Kind::Token(Name));
            let parts: Vec<&[u16]> = parts.map(|(_, r)| &s[r.clone()]).collect();
            let same =
                |(part, known): (&&[u16], &Vec<u16>)| decoded(part).eq(known.iter().copied());
            names
                .iter()
                .any(|name| name.len() == parts.len() && parts.iter().zip(name).all(same))
        };
        let extension = kind == N::Mention && extensions.is_some_and(known);
        if extension {
            kind = N::Extension
        }
        if extension || kind == N::Hashtag {
            let pairs = pairs.get_or_insert_with(|| parentheses(s, end));
            let pair = pairs.binary_search_by_key(&end, |p| p.0);
            let close = pair.map_or(0, |i| pairs[i].1);
            if close > 0 {
                mark(out, NameMark, end..end + 1);
                mark(out, Value, end + 1..close);
                mark(out, NameMark, close..close + 1);
                end = close + 1
            } else if extension {
                mark(out, NameMark, end..end + 1);
                end += 1
            }
        }
    }
    out.push((Kind::Node(kind), from..end));
    Some(end)
}

/// A link or an image, with where its text ends.
struct Bracketed {
    start: usize,
    close: usize,
    end: usize,
    image: bool,
}
/// The inline syntax of a text, in no order.
fn scan(s: &[u16], extensions: Option<&Extensions>, out: &mut Out) {
    let mut runs: Vec<Run> = vec![];
    // Where each `[` is, whether it is an image's, and the links before it.
    let mut brackets: Vec<(usize, bool, usize)> = vec![];
    // In the order that they end.
    let mut links: Vec<Bracketed> = vec![];
    // Where the last link without an address starts, and the last other link. A
    // link can't hold another, so a `[` that is still open before one is only text.
    // But a link with an address wins over those without one in it.
    let (mut bare, mut last) = (0, 0);
    // The last run of backticks of each length.
    let mut ticks: Option<Vec<usize>> = None;
    // Which of the long sorts of HTML have no more ends.
    let mut endless = [false; LONG.len()];
    // The last bare address. A `#` or `@` in it starts no name.
    let mut address = 0..0;
    // Where it would end without a link around it. So many in a row don't each read
    // to there.
    let mut gap = 0;
    let mut pairs = None;
    let mut at = 0;
    while at < s.len() {
        let c = s[at];
        let from = at;
        at += 1;
        match c {
            92 if s.get(at).is_some_and(|&c| ascii_punctuation(c)) => {
                at += 1;
                mark(out, Escape, from..at)
            }
            92 if s.get(at).is_some_and(|&c| matches!(c, 10 | 13)) => {
                mark(out, HardBreak, from..at)
            }
            32 => {
                while s.get(at) == Some(&32) {
                    at += 1
                }
                if at - from > 1 && s.get(at).is_some_and(|&c| matches!(c, 10 | 13)) {
                    mark(out, HardBreak, from..at)
                }
            }
            35 | 64 if from >= address.end && starts(s, from) => {
                if let Some(end) = named(s, from, extensions, &mut pairs, out) {
                    at = end
                }
            }
            58 if from >= address.end && s.get(at..at + 2) == Some(&[47, 47]) => {
                if gap < at {
                    let ends = |&c: &u16| white(c) || c == 60;
                    gap = s[at..].iter().position(ends).map_or(s.len(), |i| at + i)
                }
                address = from..gap
            }
            38 => {
                if let Some(end) = entity(s, from) {
                    at = end;
                    mark(out, Entity, from..at)
                }
            }
            60 => {
                if let Some(end) = autolink(s, from) {
                    at = end;
                    out.push((Kind::Node(N::Autolink), from..at));
                    mark(out, LinkMark, from..from + 1);
                    mark(out, Url, from + 1..at - 1);
                    mark(out, LinkMark, at - 1..at)
                } else if let Some(sort) = long(s, from) {
                    if endless[sort] {
                        continue;
                    }
                    let (open, close) = LONG[sort];
                    // `<!-->` and `<!--->` are comments too.
                    let inside = from + open.len() - if sort == 0 { 2 } else { 0 };
                    match find(s, inside, close) {
                        Some(end) => {
                            at = end + close.len();
                            mark(out, Html, from..at)
                        }
                        None => endless[sort] = true,
                    }
                } else if let Some(end) = tag(s, from) {
                    at = end;
                    mark(out, Html, from..at)
                }
            }
            96 => {
                while s.get(at) == Some(&96) {
                    at += 1
                }
                let n = at - from;
                let last = ticks.get_or_insert_with(|| {
                    let mut last = vec![];
                    let mut i = from;
                    while i < s.len() {
                        let n = s[i..].iter().take_while(|&&c| c == 96).count();
                        if n >= last.len() {
                            last.resize(n + 1, 0)
                        }
                        last[n] = i;
                        i += n.max(1)
                    }
                    last
                });
                if last[n] > from {
                    let mut i = at;
                    while i < s.len() {
                        let m = s[i..].iter().take_while(|&&c| c == 96).count();
                        if m == n {
                            break;
                        }
                        i += m.max(1)
                    }
                    out.push((Kind::Node(N::CodeSpan), from..i + n));
                    mark(out, CodeMark, from..at);
                    mark(out, CodeMark, i..i + n);
                    at = i + n
                }
            }
            42 | 95 | 126 => {
                while s.get(at) == Some(&c) {
                    at += 1
                }
                if c == 126 && at - from > 2 {
                    continue;
                }
                let before = beside(before(s, from));
                let after = beside(char::decode_utf16(s[at..].iter().copied()).next());
                let left = !after.0 && (!after.1 || before.0 || before.1);
                let right = !before.0 && (!before.1 || after.0 || after.1);
                runs.push(Run {
                    c,
                    at: from,
                    len: at - from,
                    whole: at - from,
                    opens: left && (c != 95 || !right || before.1),
                    closes: right && (c != 95 || !left || after.1),
                })
            }
            33 | 91 if c == 91 || s.get(at) == Some(&91) => {
                let image = c == 33;
                let open = from + usize::from(image);
                let Some(end) = wiki(s, open) else {
                    // With an address it is a link.
                    if let Some(end) = note(s, open)
                        && (s.get(end) != Some(&40) || target(s, end, &mut vec![]).is_none())
                    {
                        at = end;
                        out.push((Kind::Node(N::FootnoteReference), open..at));
                        mark(out, LinkMark, open..open + 2);
                        mark(out, Label, open + 2..at - 1);
                        mark(out, LinkMark, at - 1..at)
                    } else {
                        at = open + 1;
                        brackets.push((from, image, links.len()))
                    }
                    continue;
                };
                at = end;
                let kind = if image { N::Embed } else { N::WikiLink };
                out.push((Kind::Node(kind), from..at));
                mark(out, LinkMark, from..open + 2);
                page(s, open + 2..at - 2, out);
                mark(out, LinkMark, at - 2..at);
                if !image {
                    last = from
                }
            }
            93 => {
                let Some((start, image, before)) = brackets.pop() else {
                    continue;
                };
                if !image && start < last {
                    continue;
                }
                let open = start + 1 + usize::from(image);
                let found = out.len();
                let to = target(s, at, out);
                out.truncate(found);
                let addressed = to.is_some() && s[at] == 40;
                // A text alone is a link too, if it can be the label of one.
                let alone = || label(s, open - 1).filter(|&end| end == at);
                let whole = match to {
                    Some(end) if s[at] == 91 && end == at + 2 => alone().map(|_| end),
                    Some(end) => Some(end),
                    None => alone(),
                };
                let Some(end) = whole.filter(|_| image || addressed || start >= bare) else {
                    continue;
                };
                at = end;
                if start < address.start {
                    address.end = address.end.min(at)
                }
                if !image && addressed {
                    let inner = links.split_off(before);
                    links.extend(inner.into_iter().filter(|link| link.image));
                    last = start
                } else if !image {
                    bare = start
                }
                links.push(Bracketed {
                    start,
                    close: from,
                    end,
                    image,
                })
            }
            _ => {}
        }
    }
    // Emphasis is either in the text of a link or around the link, so it needs to
    // know which links there are.
    let mut runs = runs.into_iter().peekable();
    let mut open = vec![];
    for link in links {
        let kind = if link.image { N::Image } else { N::Link };
        let text = link.start + 1 + usize::from(link.image);
        out.push((Kind::Node(kind), link.start..link.end));
        mark(out, LinkMark, link.start..text);
        mark(out, LinkMark, link.close..link.close + 1);
        target(s, link.close + 1, out);
        while let Some(run) = runs.next_if(|run| run.at < link.close) {
            open.push(run)
        }
        let inside = open.partition_point(|run: &Run| run.at < link.start);
        pair(&open[inside..], out);
        open.truncate(inside)
    }
    open.extend(runs);
    pair(&open, out)
}

/// Text that is in pieces, because each line can start with marks.
#[derive(Default)]
struct Content {
    text: Vec<u16>,
    /// Where each piece starts, here and in the document. There is something else
    /// in the document between two pieces.
    pieces: Vec<(usize, usize)>,
}
impl Content {
    fn add(&mut self, at: usize, text: &[u16]) {
        if self.text.is_empty() || self.place(self.text.len()) != at {
            self.pieces.push((self.text.len(), at))
        }
        self.text.extend_from_slice(text)
    }
    fn place(&self, at: usize) -> usize {
        let i = self.pieces.partition_point(|p| p.0 <= at) - 1;
        at - self.pieces[i].0 + self.pieces[i].1
    }
    /// Give what was found from an offset on its place in the document. An element
    /// holds what is between its pieces, and a token is one in each piece.
    fn put(&self, from: usize, found: Out, out: &mut Out) {
        for (kind, r) in found {
            let (mut start, end) = (r.start + from, r.end + from);
            if let Kind::Token(_) = kind {
                let next = self.pieces.partition_point(|p| p.0 <= start);
                for &(cut, _) in self.pieces[next..].iter().take_while(|p| p.0 < end) {
                    out.push((kind, self.place(start)..self.place(cut - 1) + 1));
                    start = cut
                }
            }
            // An end belongs to the piece before it.
            out.push((kind, self.place(start)..self.place(end - 1) + 1))
        }
    }
    fn read(&self, from: usize, extensions: Option<&Extensions>, out: &mut Out) {
        let mut found = vec![];
        scan(&self.text[from..], extensions, &mut found);
        self.put(from, found, out)
    }
}
/// A line with where it starts, and how much of it comes before its own text.
struct Row<'a> {
    at: usize,
    skip: usize,
    line: &'a Line<Markdown>,
}
impl Row<'_> {
    fn end(&self) -> usize {
        self.at + self.line.source.len()
    }
    fn touches(&self, range: &Range<usize>) -> bool {
        self.at <= range.end && range.start <= self.end()
    }
    /// The line's tokens, with where each starts.
    fn tokens(&self) -> impl Iterator<Item = (T, usize, &[u16])> {
        let mut at = 0;
        self.line.tokens.iter().map(move |t| {
            let from = at;
            at += t.width;
            (t.kind, self.at + from, &self.line.source[from..at])
        })
    }
    /// Those that are its own text.
    fn own(&self) -> impl Iterator<Item = (T, usize, &[u16])> {
        let own = self.at + self.skip;
        self.tokens().skip_while(move |(_, at, _)| *at < own)
    }
}
pub(crate) fn inside(
    extensions: Option<&Extensions>,
    rows: &[(usize, &Line<Markdown>)],
    skip: usize,
    range: &Range<usize>,
    f: &mut dyn FnMut(ElementKind<Markdown>, Range<usize>, usize),
) -> bool {
    let kind = rows[0].1.syntax.kind;
    if !matches!(kind, N::Heading | N::Paragraph | N::SetextHeading) {
        return false;
    }
    let rows: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(i, &(at, line))| {
            let skip = if i == 0 { skip } else { crate::margin(line) };
            Row { at, skip, line }
        })
        .collect();
    let mut out = vec![];
    // A table starts with the line before its delimiters.
    let table = rows
        .iter()
        .position(|row| row.line.syntax.kind == N::TableDelimiter)
        .map_or(rows.len(), |i| i - 1);
    let (text, table) = rows.split_at(table);
    if let [first, ..] = text {
        prose(kind, first.at + first.skip, text, extensions, &mut out)
    }
    if let [first, .., last] = table {
        out.push((Kind::Node(N::Table), first.at + first.skip..last.end()));
        for (i, row) in table.iter().enumerate() {
            cut(i, row, range, extensions, &mut out)
        }
    }
    finish(&rows, range, out, f);
    true
}
/// Definitions, then a paragraph or a heading.
fn prose(kind: N, start: usize, rows: &[Row], extensions: Option<&Extensions>, out: &mut Out) {
    let mut content = Content::default();
    let end = rows[rows.len() - 1].end();
    let underline = rows[rows.len() - 1].line.syntax.kind == N::Underline;
    let last = rows.len() - 1 - usize::from(underline);
    for (i, row) in rows[..=last].iter().enumerate() {
        // A line break between two lines is part of their text.
        for (kind, at, text) in row.own() {
            if matches!(kind, Text | More) || kind == Eol && i < last {
                content.add(at, text)
            }
        }
    }
    let mut from = 0;
    if kind == N::Heading {
        heading(&mut content, out)
    } else {
        let mut found = vec![];
        while let Some(next) = definition(&content.text, from, &mut found) {
            from = next
        }
        content.put(0, found, out)
    }
    let start = if from == 0 {
        start
    } else if from < content.text.len() {
        content.place(from)
    } else {
        // The last definition ends with its line.
        if let Some((_, r)) = out
            .iter_mut()
            .rfind(|(k, _)| *k == Kind::Node(N::Definition))
        {
            r.end = end
        }
        return;
    };
    out.push((Kind::Node(kind), start..end));
    let text = &content.text[from..];
    if let [91, 9 | 32 | 88 | 120, 93, after, ..] = text
        && from == 0
        && kind == N::Paragraph
        && space(*after)
        && starts_item(rows[0].line)
    {
        let at = content.place(0);
        mark(out, TaskMark, at..at + 3);
        from = 3
    }
    if from < content.text.len() {
        content.read(from, extensions, out)
    }
}
/// Whether a line's block is the first in an item, on the line of its mark or
/// on the next.
fn starts_item(line: &Line<Markdown>) -> bool {
    let at = Opened::new(&line.syntax, line.before(), line.after());
    if at.new {
        matches!(
            line.after().stack.open().last(),
            Some(Container::Item { .. })
        )
    } else {
        !at.ended && line.before().mode == Mode::Empty
    }
}
/// Take the `#` that close a heading out of its text, and the space at its end.
fn heading(content: &mut Content, out: &mut Out) {
    let Some(&(_, at)) = content.pieces.first() else {
        return;
    };
    let s = &mut content.text;
    let trim = |s: &mut Vec<u16>| {
        while s.last().is_some_and(|&c| space(c)) {
            s.pop();
        }
    };
    trim(s);
    let start = s.len() - s.iter().rev().take_while(|&&c| c == 35).count();
    if start == 0 || space(s[start - 1]) {
        mark(out, Hashes, at + start..at + s.len());
        s.truncate(start);
        trim(s)
    }
}
/// A table's row, with its cells if it touches the range.
fn cut(i: usize, row: &Row, range: &Range<usize>, extensions: Option<&Extensions>, out: &mut Out) {
    let kind = match i {
        0 => N::TableHeader,
        1 => return,
        _ => N::TableRow,
    };
    out.push((Kind::Node(kind), row.at + row.skip..row.end()));
    if !row.touches(range) {
        return;
    }
    let text = |part: &(T, _, _)| matches!(part.0, Text | More | Cells);
    for (_, at, text) in row.own().filter(text) {
        cells(text, &mut |a, b, divider| {
            if divider {
                return mark(out, CellMark, at + a..at + b);
            }
            out.push((Kind::Node(N::Cell), at + a..at + b));
            if a < b {
                let mut cell = Content::default();
                cell.add(at + a, &text[a..b]);
                cell.read(0, extensions, out)
            }
        });
    }
}
/// Give the elements in order, with the text between them.
fn finish(
    rows: &[Row],
    range: &Range<usize>,
    mut out: Out,
    f: &mut dyn FnMut(ElementKind<Markdown>, Range<usize>, usize),
) {
    // The text beside the range goes on to the next end of an element.
    let ends = |out: &Out, f: &mut dyn FnMut(usize)| {
        out.iter().for_each(|(_, r)| {
            f(r.start);
            f(r.end)
        })
    };
    let (mut low, mut high) = (0, usize::MAX);
    ends(&out, &mut |at| {
        if at < range.start {
            low = low.max(at)
        } else if at > range.end {
            high = high.min(at)
        }
    });
    out.retain(|(_, r)| r.start <= high && low <= r.end);
    let mut cuts = vec![];
    ends(&out, &mut |at| cuts.push(at));
    cuts.sort_unstable();
    cuts.dedup();
    let token = |kind: &ElementKind<Markdown>| matches!(kind, Kind::Token(_));
    let mut taken: Vec<_> = out
        .iter()
        .filter(|e| token(&e.0))
        .map(|e| e.1.clone())
        .collect();
    taken.sort_unstable_by_key(|r| r.start);
    let (mut cut, mut take) = (0, 0);
    for row in rows {
        if !row.touches(range) {
            continue;
        }
        // What comes before the block isn't part of it.
        let from = rows[0].at + rows[0].skip;
        for (kind, start, text) in row.tokens().filter(|t| t.1 >= from) {
            let kind = if matches!(kind, More | Cells) {
                Text
            } else {
                kind
            };
            if text.is_empty() {
                out.push((Kind::Token(kind), start..start))
            }
            let (mut from, end) = (start, start + text.len());
            while from < end {
                cut += cuts[cut..].iter().take_while(|&&c| c <= from).count();
                take += taken[take..].iter().take_while(|r| r.end <= from).count();
                let to = cuts.get(cut).map_or(end, |&c| c.min(end));
                if taken.get(take).is_none_or(|r| r.start > from) {
                    out.push((Kind::Token(kind), from..to))
                }
                from = to
            }
        }
    }
    out.retain(|(_, r)| r.start <= range.end && range.start <= r.end);
    // What holds the other comes first, and an empty cell before what follows it.
    out.sort_by_key(|(kind, r)| {
        (
            r.start,
            !r.is_empty(),
            std::cmp::Reverse(r.end),
            token(kind),
        )
    });
    let mut open: Vec<usize> = vec![];
    for (kind, r) in out {
        while open.last().is_some_and(|&end| end <= r.start) {
            open.pop();
        }
        let depth = open.len();
        if !token(&kind) {
            open.push(r.end)
        }
        f(kind, r, depth)
    }
}
