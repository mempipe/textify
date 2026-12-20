//! Mindmap statements follow Mermaid 11.17.2's lexer precedence. Unquoted
//! descriptions recover at the line ending so the next topic keeps its parent.
use super::{MermaidToken, MermaidToken::*, Mode, Quote, space, spaces, starts};

type Emit<'a> = dyn FnMut(MermaidToken, usize) + 'a;

pub(super) fn line(line: &[u16], mode: Mode, emit: &mut Emit<'_>) -> Mode {
    let i = spaces(line);
    let mut text = &line[i..];
    if mode != Mode::Literal && text.starts_with(&[37, 37]) {
        emit(Indent, i);
        emit(Comment, text.len());
        return mode;
    }
    match mode {
        Mode::Quote(q) => return quoted(line, q, 0, emit),
        Mode::Icon => return icon(line, Literal, emit),
        _ => {}
    }
    emit(Indent, i);
    if text == [126; 3] {
        emit(Fence, 3);
        return if mode == Mode::Literal {
            Mode::Body
        } else {
            Mode::Literal
        };
    }
    if mode == Mode::Literal {
        emit(Literal, text.len());
        return mode;
    }
    while text.starts_with(&[58; 2]) && starts(text, b"::icon(") {
        emit(Keyword, 7);
        let rest = &text[7..];
        let Some(tail) = rest.strip_prefix(&[41]) else {
            return icon(rest, Value, emit);
        };
        emit(Close, 1);
        if tail.first().is_none_or(|&c| space(c)) || tail.starts_with(&[37, 37]) {
            trailing(tail, emit);
            return Mode::Body;
        }
        text = tail;
    }
    if text.starts_with(&[58; 3]) {
        emit(Keyword, 3);
        emit(Value, text.len() - 3);
        return Mode::Body;
    }
    topic(text, emit)
}

fn icon(s: &[u16], kind: MermaidToken, emit: &mut Emit<'_>) -> Mode {
    if let Some(n) = s.iter().position(|&c| c == 41) {
        emit(kind, n);
        emit(Close, 1);
        trailing(&s[n + 1..], emit);
        Mode::Body
    } else {
        emit(kind, s.len());
        Mode::Icon
    }
}

fn topic(text: &[u16], emit: &mut Emit<'_>) -> Mode {
    // At the start of a statement '-)' wins. After an ID the '-' belongs to it.
    let id = if text.starts_with(&[45, 41]) {
        0
    } else {
        text.iter()
            .position(|&c| matches!(c, 40 | 41 | 91 | 123 | 125))
            .unwrap_or(text.len())
    };
    if id == text.len() {
        emit(Label, id);
        return Mode::Body;
    }
    // A lone CR may separate two topics in Mermaid.
    if text.contains(&13) {
        emit(Unknown, text.len());
        return Mode::Body;
    }
    let open = match &text[id..] {
        [40, 40 | 45, ..] | [41, 41, ..] | [123, 123, ..] | [45, 41, ..] => 2,
        [40 | 41 | 91, ..] => 1,
        _ => {
            emit(Id, id);
            emit(Unknown, text.len() - id);
            return Mode::Body;
        }
    };
    emit(Id, id);
    emit(Open, open);
    let s = skip_empty_quotes(&text[id + open..], emit);
    match s {
        [34, 96, ..] => return quoted(s, Quote::Markdown, 2, emit),
        [34, ..] => return quoted(s, Quote::Plain, 1, emit),
        _ => {}
    }
    let n = if s.starts_with(&[45, 41]) {
        0
    } else {
        s.iter()
            .position(|&c| matches!(c, 40 | 41 | 93 | 125))
            .unwrap_or(s.len())
    };
    emit(Label, n);
    close(&s[n..], n == 0, emit);
    Mode::Body
}

// Empty quote pairs emit no description in Mermaid, on either side of the label.
fn skip_empty_quotes<'a>(mut s: &'a [u16], emit: &mut Emit<'_>) -> &'a [u16] {
    while let [34, 34, rest @ ..] | [34, 96, 96, 34, rest @ ..] = s {
        emit(Literal, s.len() - rest.len());
        s = rest;
    }
    s
}

fn quoted(s: &[u16], mut q: Quote, prefix: usize, emit: &mut Emit<'_>) -> Mode {
    let kind = if prefix == 0 { Literal } else { Label };
    for i in prefix..s.len() {
        // Mermaid rewrites ="..." inside <word ...> before lexing. A tag
        // and its attribute values can both cross line boundaries.
        q = match (q, &s[i..]) {
            (Quote::Plain, [60, 48..=57 | 65..=90 | 95 | 97..=122, ..]) => Quote::Tag,
            (Quote::Tag, [62, ..]) => Quote::Plain,
            (Quote::Tag, [34, tail @ ..])
                if i > 0 && s[i - 1] == 61 && !closes_before_comment(tail) =>
            {
                Quote::Attribute
            }
            (Quote::Attribute, [34, ..]) => Quote::Tag,
            (Quote::Markdown, [96, 34, tail @ ..])
            | (Quote::Plain | Quote::Tag, [34, tail @ ..]) => {
                emit(kind, s.len() - tail.len());
                close(skip_empty_quotes(tail, emit), false, emit);
                return Mode::Body;
            }
            _ => q,
        };
    }
    emit(kind, s.len());
    Mode::Quote(q)
}

fn closer(s: &[u16]) -> Option<usize> {
    match s {
        [40, 40 | 45, ..] | [41, 41, ..] | [125, 125, ..] | [45, 41, ..] => Some(2),
        [40 | 41 | 93, ..] => Some(1),
        _ => None,
    }
}

// A comment may itself contain quotes. Keep it outside a completed shape.
fn closes_before_comment(s: &[u16]) -> bool {
    closer(s).is_some_and(|n| s[n + spaces(&s[n..])..].starts_with(&[37, 37]))
}

fn close(s: &[u16], empty: bool, emit: &mut Emit<'_>) {
    let Some(width) = closer(s) else {
        let rest = &s[spaces(s)..];
        if s == [125] {
            emit(Close, 1);
            emit(MissingClose, 0);
        } else if rest.is_empty() || rest.starts_with(&[37, 37]) {
            emit(MissingClose, 0);
            trailing(s, emit);
        } else {
            emit(Unknown, s.len());
        }
        return;
    };
    if empty {
        emit(MissingLabel, 0);
    }
    emit(Close, width);
    trailing(&s[width..], emit);
}

fn trailing(s: &[u16], emit: &mut Emit<'_>) {
    let n = spaces(s);
    emit(Space, n);
    let rest = &s[n..];
    if s.contains(&13) {
        emit(Unknown, rest.len());
    } else if rest.starts_with(&[37, 37]) {
        emit(Comment, rest.len());
    } else if rest.starts_with(&[58; 3]) || starts(rest, b"::icon(") {
        emit(Unknown, rest.len());
    } else if !rest.is_empty() {
        emit(Unexpected, rest.len());
    }
}
