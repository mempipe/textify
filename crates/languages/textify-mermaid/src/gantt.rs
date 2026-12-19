//! Gantt lines, read as Mermaid 11.17.2's lexer reads them. Its keywords
//! ignore case and win over a task name. A value runs to the end of the line,
//! or stops at `#` or `;`, as each keyword's rule says.
use super::{MermaidToken, MermaidToken::*, Mode, eq, space};

pub(crate) const GANTT: &[u8] = b"gantt";
const TAGS: [&[u8]; 5] = [b"active", b"done", b"crit", b"milestone", b"vert"];
const DAYS: [&[u8]; 7] = [
    b"monday",
    b"tuesday",
    b"wednesday",
    b"thursday",
    b"friday",
    b"saturday",
    b"sunday",
];
const WEEKEND: [&[u8]; 2] = [b"friday", b"saturday"];
/// Keywords followed by a value, and the units that end it.
const VALUED: [(&[u8], &[u16]); 7] = [
    (b"dateFormat", &[35, 59]),
    (b"axisFormat", &[35, 59]),
    (b"tickInterval", &[35, 59]),
    (b"includes", &[35, 59]),
    (b"excludes", &[35, 59]),
    (b"todayMarker", &[59]),
    (b"title", &[]),
];

// Inlined, it is unrolled for each keyword, which adds 5 KB to every Wasm
// module with Mermaid.
#[inline(never)]
fn starts(s: &[u16], word: &[u8]) -> bool {
    s.len() >= word.len()
        && s.iter()
            .zip(word)
            .all(|(&c, &w)| c < 128 && (c as u8).eq_ignore_ascii_case(&w))
}
/// A word boundary after the first `n` units, as `\b` in JavaScript.
fn boundary(s: &[u16], n: usize) -> bool {
    s.get(n)
        .is_none_or(|&c| !(c < 128 && (c as u8).is_ascii_alphanumeric() || c == 95))
}
/// Where Mermaid's lexer starts a token, it skips the rest of the line from a
/// `%`, or from any unit but `}` before one.
fn comment(s: &[u16]) -> bool {
    s.first() == Some(&37) || s.get(1) == Some(&37) && s.first() != Some(&125)
}
fn spaces(s: &[u16]) -> usize {
    s.iter().take_while(|&&c| space(c)).count()
}
fn trimmed(s: &[u16]) -> usize {
    s.len() - s.iter().rev().take_while(|&&c| space(c)).count()
}
/// `\d\d\d\d-\d\d-\d\d\b`, which Mermaid reads as a date no statement takes.
fn date(s: &[u16]) -> bool {
    let digit = |i: usize| s.get(i).is_some_and(|&c| matches!(c, 48..=57));
    (0..10).all(|i| {
        if i == 4 || i == 7 {
            s.get(i) == Some(&45)
        } else {
            digit(i)
        }
    }) && boundary(s, 10)
}

/// Reads one line of a Gantt chart, without its line ending, and returns the
/// mode for the next line.
// `emit` is `dyn` here and below, so that the Mermaid and Markdown lexers share
// one copy of this code. A copy for each adds 14 KB to every Wasm module.
pub(crate) fn line(line: &[u16], emit: &mut dyn FnMut(MermaidToken, usize)) -> Mode {
    let i = spaces(line);
    emit(Indent, i);
    let text = &line[i..];
    let after = |n: usize| &text[n + spaces(&text[n..])..];
    if text.is_empty() {
    } else if comment(text) {
        emit(Comment, text.len())
    } else if starts(text, b"accDescr") && after(8).first() == Some(&123) {
        emit(Literal, text.len());
        if !text.contains(&125) {
            return Mode::Description;
        }
    } else if starts(text, b"accTitle") && after(8).first() == Some(&58)
        || starts(text, b"accDescr") && after(8).first() == Some(&58)
        || starts(text, b"click") && text.get(5).is_some_and(|&c| space(c))
    {
        emit(Literal, text.len())
    } else if starts(text, GANTT) && boundary(text, 5)
        || date(text)
        || starts(text, b"accDescription") && text.get(14).is_some_and(|&c| space(c))
    {
        // Mermaid's lexer has a token for each of these, and no statement takes it.
        emit(Unexpected, text.len())
    } else if let Some((word, stop)) = VALUED
        .into_iter()
        .find(|(w, _)| starts(text, w) && text.get(w.len()).is_none_or(|&c| space(c)))
    {
        emit(Keyword, word.len());
        value(&text[word.len()..], stop, emit)
    } else if let Some(word) = [&b"inclusiveEndDates"[..], b"topAxis"]
        .into_iter()
        .find(|w| starts(text, w) && boundary(text, w.len()))
    {
        emit(Keyword, word.len());
        rest(&text[word.len()..], emit)
    } else if let Some((word, days)) = [(&b"weekday"[..], &DAYS[..]), (b"weekend", &WEEKEND[..])]
        .into_iter()
        .find(|(w, _)| starts(text, w) && boundary(text, w.len()))
    {
        let at = word.len() + spaces(&text[word.len()..]);
        let day = days
            .iter()
            .find(|d| at > word.len() && starts(&text[at..], d) && boundary(text, at + d.len()));
        match day {
            // Without a day, Mermaid reads a task, which a colon completes.
            None if text.contains(&58) => tasks(task(text, emit), emit),
            Some(day) => {
                emit(Keyword, word.len());
                emit(Space, at - word.len());
                emit(Value, day.len());
                rest(&text[at + day.len()..], emit)
            }
            None => {
                emit(Keyword, word.len());
                emit(Space, at - word.len());
                let width = trimmed(&text[at..]);
                emit(if width == 0 { MissingValue } else { Unexpected }, width);
                emit(Space, text.len() - at - width)
            }
        }
    } else if starts(text, b"section") && text.get(7).is_none_or(|&c| space(c)) {
        emit(Section, 7);
        value(&text[7..], &[], emit)
    } else {
        tasks(task(text, emit), emit)
    }
    Mode::Gantt
}

/// A keyword's value, which runs to the end of the line or to a unit in `stop`.
fn value(s: &[u16], stop: &[u16], emit: &mut dyn FnMut(MermaidToken, usize)) {
    let lead = spaces(s);
    emit(Space, lead);
    let s = &s[lead..];
    let end = s.iter().position(|c| stop.contains(c)).unwrap_or(s.len());
    let width = trimmed(&s[..end]);
    emit(if width == 0 { MissingValue } else { Value }, width);
    emit(Space, end - width);
    tasks(&s[end..], emit)
}
/// What follows a keyword with no value, which Mermaid reads as more statements.
fn rest(s: &[u16], emit: &mut dyn FnMut(MermaidToken, usize)) {
    let lead = spaces(s);
    emit(Space, lead);
    let s = &s[lead..];
    if comment(s) {
        emit(Comment, s.len())
    } else if !s.is_empty() {
        tasks(task(s, emit), emit)
    }
}

/// The tasks after the data before them, each from the `;` or `#` that ended
/// the data.
fn tasks(mut s: &[u16], emit: &mut dyn FnMut(MermaidToken, usize)) {
    while !s.is_empty() {
        if comment(s) {
            return emit(Comment, s.len());
        }
        let rest = &s[1..];
        if spaces(rest) == rest.len() {
            emit(Unexpected, 1);
            return emit(Space, rest.len());
        }
        emit(Separator, 1);
        s = task(rest, emit)
    }
}
/// One task. Returns what follows its data, from a `;` or `#`.
fn task<'a>(s: &'a [u16], emit: &mut dyn FnMut(MermaidToken, usize)) -> &'a [u16] {
    let lead = spaces(s);
    emit(Space, lead);
    let s = &s[lead..];
    let colon = s.iter().position(|&c| c == 58);
    let name = &s[..colon.unwrap_or(s.len())];
    let width = trimmed(name);
    emit(if width == 0 { MissingName } else { Name }, width);
    emit(Space, name.len() - width);
    let Some(colon) = colon else {
        emit(MissingColon, 0);
        return &[];
    };
    let s = &s[colon..];
    if s.get(1) == Some(&37) {
        // Mermaid reads `:%` as the start of a comment.
        emit(Unexpected, s.len());
        return &[];
    }
    emit(Colon, 1);
    let s = &s[1..];
    let end = s
        .iter()
        .position(|&c| c == 35 || c == 59)
        .unwrap_or(s.len());
    fields(&s[..end], emit);
    &s[end..]
}

/// The fields after the colon. Leading tags are counted apart. After them,
/// one field is the end, two are the start and the end, and three are the ID,
/// the start and the end, as Mermaid reads them.
fn fields(data: &[u16], emit: &mut dyn FnMut(MermaidToken, usize)) {
    let tag = |f: &[u16]| {
        let f = &f[spaces(f).min(trimmed(f))..trimmed(f)];
        TAGS.iter().any(|t| eq(f, t))
    };
    let tags = data.split(|&c| c == 44).take_while(|f| tag(f)).count();
    let count = data.split(|&c| c == 44).count() - tags;
    let roles: &[MermaidToken] = match count {
        0 => &[],
        1 => &[End],
        2 => &[Start, End],
        _ => &[Id, Start, End],
    };
    for (i, part) in data.split(|&c| c == 44).enumerate() {
        let lead = spaces(part);
        let width = trimmed(part).max(lead) - lead;
        let tail = part.len() - lead - width;
        let Some(&role) = i.checked_sub(tags).map_or(Some(&Tag), |j| roles.get(j)) else {
            // Mermaid gives a task with more fields no dates at all.
            emit(Unexpected, 1 + lead + width);
            emit(Space, tail);
            continue;
        };
        emit(Comma, usize::from(i > 0));
        emit(Space, lead);
        let field = &part[lead..lead + width];
        match role {
            Start => reference(field, b"after", Start, MissingStart, emit),
            End => reference(field, b"until", End, MissingEnd, emit),
            _ => emit(if width == 0 { MissingId } else { role }, width),
        }
        emit(Space, tail);
    }
    if count == 0 {
        emit(MissingEnd, 0)
    }
}
/// A start or an end, which may name tasks after `after` or `until`.
fn reference(
    field: &[u16],
    keyword: &[u8],
    role: MermaidToken,
    missing: MermaidToken,
    emit: &mut dyn FnMut(MermaidToken, usize),
) {
    let k = keyword.len();
    let named =
        field.get(..k).is_some_and(|w| eq(w, keyword)) && field.get(k).is_none_or(|&c| space(c));
    if !named {
        return emit(if field.is_empty() { missing } else { role }, field.len());
    }
    emit(Keyword, k);
    let gap = spaces(&field[k..]);
    emit(Space, gap);
    // Mermaid follows the ASCII words and hyphens up to anything else, which
    // it ignores.
    let s = &field[k + gap..];
    let ids = s
        .iter()
        .take_while(|&&c| matches!(c, 32 | 45 | 48..=57 | 65..=90 | 95 | 97..=122))
        .count();
    if ids == 0 {
        emit(MissingTarget, 0)
    }
    let mut run = &s[..ids];
    while !run.is_empty() {
        let id = run.iter().take_while(|&&c| c != 32).count();
        emit(Reference, id);
        let gap = run[id..].iter().take_while(|&&c| c == 32).count();
        emit(Space, gap);
        run = &run[id + gap..]
    }
    emit(role, s.len() - ids)
}
