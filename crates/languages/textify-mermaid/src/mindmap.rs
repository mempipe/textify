//! Mindmap statements follow Mermaid 11.17.2's lexer precedence. Unquoted
//! descriptions recover at the line ending so the next topic keeps its parent.
use super::{MermaidToken, MermaidToken::*, Mode, Quote, space, spaces, starts};

type Emit<'a> = dyn FnMut(MermaidToken, usize) + 'a;

pub(super) fn line(line: &[u16], mode: Mode, emit: &mut Emit<'_>) -> Mode {
    let i = spaces(line);
    let text = &line[i..];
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
    if !text.starts_with(&[58; 2]) {
        return topic(text, emit);
    }
    // Mermaid accepts one run of indentation, even after empty icons.
    let mut text = empty_icons(text, emit);
    if i == 0 && !only_trivia(text) {
        let n = spaces(text);
        if n > 0 {
            emit(Indent, n);
            text = empty_icons(&text[n..], emit);
        }
    }
    if text.first().is_some_and(|&c| space(c)) || text.starts_with(&[37, 37]) {
        trailing(text, emit);
        return Mode::Body;
    }
    if starts(text, b"::icon(") {
        emit(Keyword, 7);
        return icon(&text[7..], Value, emit);
    }
    if text.starts_with(&[58; 3]) {
        emit(Keyword, 3);
        emit(Value, text.len() - 3);
        return Mode::Body;
    }
    topic(text, emit)
}

fn empty_icons<'a>(mut s: &'a [u16], emit: &mut Emit<'_>) -> &'a [u16] {
    while s.starts_with(&[58; 2]) && starts(s, b"::icon()") {
        emit(Keyword, 7);
        emit(Close, 1);
        s = &s[8..];
    }
    s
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
    use Quote::*;
    let kind = if prefix == 0 { Literal } else { Label };
    let mut finish = |tail: Option<&[u16]>, next| {
        if let Some(tail) = tail {
            emit(kind, s.len() - tail.len());
            close(skip_empty_quotes(tail, emit), false, emit);
        } else {
            emit(kind, s.len());
        }
        next
    };
    // Preserve a possible closer and comment without diagnosing text that
    // could still be part of an attribute.
    let complete = |tail: &&[u16]| {
        let s = skip_empty_quotes(tail, &mut |_, _| {});
        closer(s).is_some_and(|n| only_trivia(&s[n..]))
    };
    let mut attribute = None;
    let mut candidate = None;
    for i in prefix..s.len() {
        // Mermaid rewrites ="..." only inside a complete <word ...> tag.
        // A later quote alone cannot prove that the tag exists.
        q = match (q, &s[i..]) {
            (Plain, [60, 48..=57 | 65..=90 | 95 | 97..=122, ..]) => Tag,
            (Tag | PendingTag, [62, ..]) => {
                candidate = None;
                Plain
            }
            (Tag | PendingTag, [34, tail @ ..]) if i > 0 && s[i - 1] == 61 => {
                attribute = Some(tail);
                // A later =" can be inside the first possible comment.
                if candidate.is_none() {
                    candidate = attribute.filter(complete);
                }
                Attribute
            }
            (Attribute, [34, ..]) => PendingTag,
            // A '>' before the second quote rules out the attribute.
            (Attribute, [62, ..]) => return finish(attribute, Mode::Body),
            (PendingTag, [34, tail @ ..]) => {
                // With or without the rewrite, the label has ended by here.
                let end = candidate.or_else(|| Some(tail).filter(complete));
                return finish(end, Mode::Body);
            }
            (Markdown, [96, 34, tail @ ..]) | (Plain | Tag, [34, tail @ ..]) => {
                return finish(Some(tail), Mode::Body);
            }
            _ => q,
        };
    }
    finish(candidate, Mode::Quote(q))
}

fn closer(s: &[u16]) -> Option<usize> {
    match s {
        [40, 40 | 45, ..] | [41, 41, ..] | [125, 125, ..] | [45, 41, ..] => Some(2),
        [40 | 41 | 93, ..] => Some(1),
        _ => None,
    }
}

fn only_trivia(s: &[u16]) -> bool {
    let s = empty_icons(s, &mut |_, _| {});
    let rest = &s[spaces(s)..];
    rest.is_empty() || rest.starts_with(&[37, 37])
}

fn close(s: &[u16], empty: bool, emit: &mut Emit<'_>) {
    let Some(width) = closer(s) else {
        let tail = s.strip_prefix(&[125]).unwrap_or(s);
        if only_trivia(tail) {
            emit(Close, s.len() - tail.len());
            emit(MissingClose, 0);
            trailing(tail, emit);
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
    let s = empty_icons(s, emit);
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
