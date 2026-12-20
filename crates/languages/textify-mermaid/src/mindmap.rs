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
    if text.starts_with(&[58; 3]) {
        emit(Keyword, 3);
        emit(Value, text.len() - 3);
    } else if text.starts_with(&[58; 2]) && starts(text, b"::icon(") {
        let rest = &text[7..];
        // An empty icon emits no statement in Mermaid. A topic can follow it.
        if let [41, c, ..] = rest
            && !space(*c)
            && *c != 37
        {
            emit(Unknown, text.len());
        } else {
            emit(Keyword, 7);
            return icon(rest, Value, emit);
        }
    } else {
        return topic(text, emit);
    }
    Mode::Body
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
    let s = &text[id + open..];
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

fn quoted(s: &[u16], q: Quote, prefix: usize, emit: &mut Emit<'_>) -> Mode {
    let kind = if prefix == 0 { Literal } else { Label };
    let end: &[u16] = match q {
        Quote::Plain => &[34],
        Quote::Markdown => &[96, 34],
    };
    let Some(n) = s[prefix..].windows(end.len()).position(|w| w == end) else {
        emit(kind, s.len());
        return Mode::Quote(q);
    };
    let width = prefix + n + end.len();
    emit(kind, width);
    close(&s[width..], prefix > 0 && n == 0, emit);
    Mode::Body
}

fn close(s: &[u16], empty: bool, emit: &mut Emit<'_>) {
    let width = match s {
        [40, 40 | 45, ..] | [41, 41, ..] | [125, 125, ..] | [45, 41, ..] => 2,
        [40 | 41 | 93, ..] => 1,
        [] => return emit(MissingClose, 0),
        [125] => {
            emit(Close, 1);
            return emit(MissingClose, 0);
        }
        // Empty quote pairs may precede or follow the actual description.
        _ => return emit(Unknown, s.len()),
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
