//! An incremental edit must equal a fresh parse: lines, tokens, states and tree.
use std::sync::Arc;
use textify_mermaid::Mermaid;
use textify_syntax::{Document, Green};

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn same_tree(a: &Green<Mermaid>, b: &Green<Mermaid>) {
    assert_eq!((a.kind(), a.width()), (b.kind(), b.width()));
    assert_eq!(a.text(), b.text());
    assert_eq!(a.child_count(), b.child_count());
    for i in 0..a.child_count() {
        let ((p, x), (q, y)) = (a.child(i).unwrap(), b.child(i).unwrap());
        assert_eq!(p, q);
        same_tree(&x, &y)
    }
}
fn verify(d: &Document<Mermaid>, source: &[u16]) {
    let fresh = Document::new(Mermaid, source);
    assert_eq!(d.line_count(), fresh.line_count());
    let mut text = vec![];
    for i in 0..d.line_count() {
        let ((p, x), (q, y)) = (d.line(i).unwrap(), fresh.line(i).unwrap());
        assert_eq!((p, q), (text.len(), text.len()));
        assert_eq!(d.line_index(p), Some(i));
        assert_eq!(x.source[..], y.source[..]);
        assert_eq!(x.tokens, y.tokens);
        assert_eq!(x.syntax, y.syntax);
        assert_eq!((x.before(), x.after()), (y.before(), y.after()));
        text.extend_from_slice(&x.source)
    }
    assert_eq!(text, source);
    assert_eq!(d.diagnostics(), fresh.diagnostics());
    same_tree(d.green(), fresh.green())
}
fn replace(
    d: &Document<Mermaid>,
    text: &mut Vec<u16>,
    range: std::ops::Range<usize>,
    insert: &[u16],
) -> Document<Mermaid> {
    let next = d.edit(range.clone(), insert).unwrap();
    text.splice(range, insert.iter().copied());
    verify(&next, text);
    next
}

const SOURCES: &[&str] = &[
    "---\na: x: y\nb: \"c\n  \\q d\ne: [f,\n  'g\n h: @i\n---\nmindmap\n  root\n",
    "mindmap\nroot\n  ::icon()a[\"\"\"<b\n title=\"(ok)\nnext\">Docs</b>\"] %% hi\n    b\n",
    "mindmap\nroot\n  a[\"`two\nlines`\"]\n  ::icon(x\n)\n  b[]\n",
    "---\ntitle: Plan\nconfig:\n  theme: dark\n---\nmindmap\n  root((Plan))\n    a[A]\n    b\n",
    "---\ntext: |\n  mindmap\n  ---\nlist: [a,\n  b]\n---\nmindmap\n  root\n~~~\n---\n~~~\n  a\n",
    "---\r\ntitle: \"open\r\nmindmap\r\n  root\r\n    %% note\r\n    a\r\n",
    "mindmap\n  root\n---\n    a\n---\n",
    "---\n{title:\nmindmap\n}\n---\nmindmap\n  root\n    a\n",
    "%% c\n\ngantt\n  section S\n  T :a1, 2026-12-01, 3d\n",
    "classDiagram\n  A[x] --> B\n---\nmindmap\n  root\n",
    "\u{a0}\n%%{init: {\n  \"theme\": \"dark\"\n}}%%\nmindmap\n  root\n    a\n",
    "gantt\n  dateFormat YYYY-MM-DD\n  section A\n    T :crit, t1, 2026-12-01, 3d\n    U :after t1, 2d; V :1d\n  accDescr {\n  x\n  }\n",
    "mindmap\nroot\n  a[\"x %%{init: {\n \"theme\": 1\n}}%%\"] %%{wrap:\nyes\n    b\n",
    "%% c %%{a: {\n}}%% %%{c: {\n}}%%\ngantt %%{b: {\n}}%%\n  A :1d %%{init: {\n x: 1\n}}%%\n  accDescr { %%{a: {\n}}%% }\n  B :1d\n",
    "sequenceDiagram\n  participant A as Web #58; app\n  A->>+B: x; B-->>A: y\n  alt a\n    Note over A,B: z\n  else b\n    loop c\n    end\n  end\n  B-xA: w\n",
    "%% c\nsequenceDiagram\npar a; opt b\n  accDescr {\n  end }\n  actor D@{\n \"a\": 1\n} as E\nend; end\nend %%{init: {\n}}%%\nD()->A: #x\n",
    "sequenceDiagram; alt a\nelse b; opt c\nend; else d; loop e\nend; end; loop f\nA->>B: x\nend\n",
    "sequenceDiagram %%{a: {\n}}%%\nloop; loop\nloop; loop\nloop; end; loop\nalt\nend; opt; opt; end\nelse\nend\n",
    "flowchart LR\n  A[\"x\n y\"]:::c --> B{y}\n subgraph s [S]\n  B-- t -->C & D\n end\n B -->\n  E\n",
    "graph TD; subgraph a; subgraph b\nA-->|\"`x\n%% c\n`\"| B; end\nC e1@==> D@{\n x: \"}\"\n} --> E\nend A\n --> B %%{a: {\n}}%%\n --> C\n",
    "gantt\r\n  title Plan 🧪\r\n  section 设计\r\n    T :t1, ,\r\n\r\n  %% [task:: t1]\r\n    U :until\r\n  section\r\n",
];
/// Characters that open, close or move a construct.
const PIECES: &[&str] = &[
    " ",
    "\n",
    "\r\n",
    "\r",
    "-",
    "---",
    "---\n",
    "\n---\n",
    "mindmap",
    "mindmap\n",
    "gantt\n",
    "~~~\n",
    ":",
    ": ",
    "|",
    "|\n",
    "[",
    "]",
    "{",
    "{\n",
    "}",
    "(",
    "#",
    "%%",
    "%%{",
    "}%%",
    "\"",
    "'",
    "\\",
    "\t",
    "x",
    "é",
    "🔥",
    "  ",
    ",",
    ";",
    "after ",
    "until ",
    "active, ",
    "section ",
    "title ",
    "excludes ",
    "accDescr {\n",
    "2026-12-01",
    "weekday ",
    "%",
    ".",
    "\u{a0}",
    "sequenceDiagram\n",
    "loop x\n",
    "alt ",
    "else ",
    "end\n",
    "->>",
    "@{",
    "flowchart LR\n",
    "subgraph x\n",
    " --> ",
    "-- ",
    "[\"",
    " & ",
];

#[test]
fn every_small_edit() {
    for source in SOURCES {
        let text = u(source);
        let d = Document::new(Mermaid, &text);
        verify(&d, &text);
        for at in 0..=text.len() {
            for piece in PIECES {
                replace(&d, &mut text.clone(), at..at, &u(piece));
            }
            for width in 1..=4 {
                if at + width <= text.len() {
                    replace(&d, &mut text.clone(), at..at + width, &[]);
                    replace(&d, &mut text.clone(), at..at + width, &u("-"));
                }
            }
        }
    }
}
#[test]
fn streams_of_edits() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut random = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below.max(1) as u64) as usize
    };
    for source in SOURCES {
        for _ in 0..40 {
            let mut text = u(source);
            let mut d = Document::new(Mermaid, &text);
            for _ in 0..120 {
                let from = random(text.len() + 1);
                let width = if random(3) == 0 { random(6) } else { 0 };
                let to = (from + width).min(text.len());
                let insert = match random(4) {
                    0 => vec![],
                    // Text taken from elsewhere moves whole constructs, which single pieces don't.
                    1 => {
                        let start = random(text.len() + 1);
                        text[start..(start + random(12)).min(text.len())].to_vec()
                    }
                    _ => u(PIECES[random(PIECES.len())]),
                };
                d = replace(&d, &mut text, from..to, &insert)
            }
        }
    }
}
#[test]
fn typing_and_deleting_a_document() {
    for source in SOURCES {
        let full = u(source);
        let mut text = vec![];
        let mut d = Document::new(Mermaid, &text);
        for (i, unit) in full.iter().enumerate() {
            d = replace(&d, &mut text, i..i, &[*unit])
        }
        while !text.is_empty() {
            // From the front, so the frontmatter loses its opening first.
            d = replace(&d, &mut text, 0..1, &[])
        }
    }
}
#[test]
fn a_frontmatter_edit_leaves_the_diagram_alone() {
    let mut source =
        String::from("---\ntitle: Plan\nconfig:\n  theme: dark\n---\nmindmap\n  root\n");
    for i in 0..10_000 {
        source += &format!("    topic {i}\n      detail\n")
    }
    let mut text = u(&source);
    let d = Document::new(Mermaid, &text);
    let lines = d.line_count();
    let value = source.find("dark").unwrap();
    let next = replace(&d, &mut text.clone(), value..value + 4, &u("forest"));
    assert_eq!(next.rebuilt, 1);
    for i in 5..lines {
        assert!(Arc::ptr_eq(d.line(i).unwrap().1, next.line(i).unwrap().1))
    }
    // A new line of frontmatter is the only line parsed.
    let next = replace(
        &d,
        &mut text.clone(),
        value + 5..value + 5,
        &u("  look: classic\n"),
    );
    assert_eq!(next.rebuilt, 1);
    // Opening a block scalar parses the frontmatter under it, and stops after the closing line.
    let key = source.find("config:").unwrap() + 7;
    let next = replace(&d, &mut text.clone(), key..key, &u(" |"));
    let under = if cfg!(feature = "yaml") { 3 } else { 1 };
    assert_eq!(next.rebuilt, under);
    // Without its closing line, the frontmatter takes the rest of the document.
    let close = source.find("---\nmindmap").unwrap();
    let open = replace(&d, &mut text, close..close + 4, &[]);
    assert_eq!(open.rebuilt, lines - 5);
    assert_eq!(open.line_count(), lines - 1);
    // Without its opening line, its first line is the header of a diagram
    // Textify doesn't read, so every line below it is text.
    let none = replace(&d, &mut u(&source), 0..4, &[]);
    assert_eq!(none.rebuilt, lines - 1);
}
#[test]
fn changing_the_header() {
    let mut text = u("mindmap\n  root((Plan))\n    a[A]\n      b\n%% c\n");
    let mut d = Document::new(Mermaid, &text);
    let original = text.clone();
    // Each header is deleted one unit at a time, which leaves the next line
    // as the header for a while, and then the next one is typed.
    for header in ["gantt", "flowchart LR", "classDiagram", "mindmap"] {
        let end = text.iter().position(|&c| c == 10).unwrap();
        for _ in 0..end {
            d = replace(&d, &mut text, 0..1, &[])
        }
        for (i, unit) in u(header).iter().enumerate() {
            d = replace(&d, &mut text, i..i, &[*unit])
        }
    }
    assert_eq!(text, original);
}

const PLAN: &str = "gantt\n  dateFormat YYYY-MM-DD\n  title Plan\n  section Design\n    Research :done, r1, 2026-12-01, 3d\n    Draft :active, d1, after r1, 5d\n  %% [task:: d1] [progress:: 60%]\n  section Build\n    Build :b1, after d1, 1w\n    Ship :until b1\n";

/// Replaces the first `find` with `insert`, and checks that `rebuilt` lines
/// are new and every other line is shared.
fn local(
    d: &Document<Mermaid>,
    text: &mut Vec<u16>,
    find: &str,
    insert: &str,
    rebuilt: usize,
) -> Document<Mermaid> {
    let at = String::from_utf16_lossy(text).find(find).unwrap();
    shared(d, text, at..at + find.len(), insert, rebuilt)
}
/// Inserts whole lines before the line that starts with `anchor`.
fn lines_before(
    d: &Document<Mermaid>,
    text: &mut Vec<u16>,
    anchor: &str,
    insert: &str,
) -> Document<Mermaid> {
    let at = String::from_utf16_lossy(text)
        .find(&format!("\n{anchor}"))
        .unwrap()
        + 1;
    shared(d, text, at..at, insert, insert.matches('\n').count())
}
fn shared(
    d: &Document<Mermaid>,
    text: &mut Vec<u16>,
    range: std::ops::Range<usize>,
    insert: &str,
    rebuilt: usize,
) -> Document<Mermaid> {
    let next = replace(d, text, range, &u(insert));
    assert_eq!(next.rebuilt, rebuilt, "{insert:?}");
    let old: Vec<_> = (0..d.line_count()).map(|i| d.line(i).unwrap().1).collect();
    let shared = (0..next.line_count())
        .filter(|&i| {
            old.iter()
                .any(|row| Arc::ptr_eq(row, next.line(i).unwrap().1))
        })
        .count();
    assert_eq!(shared, next.line_count() - rebuilt, "{insert:?}");
    next
}
#[test]
fn an_incomplete_task_leaves_the_rest_alone() {
    let mut text = u(PLAN);
    let d = Document::new(Mermaid, &text);
    let broken = local(&d, &mut text, "2026-12-01, 3d", "2026-12-01,", 1);
    assert_eq!(broken.diagnostics().len(), 1);
    let edited = local(&broken, &mut text, "1w", "2w", 1);
    assert_eq!(edited.diagnostics(), broken.diagnostics());
}
#[test]
fn incomplete_tasks_are_repaired_in_another_order() {
    let mut text = u(PLAN);
    let mut d = Document::new(Mermaid, &text);
    for (find, broken) in [
        ("r1, 2026-12-01, 3d", "r1, , 3d"),
        ("after r1", "after"),
        ("1w", ""),
    ] {
        d = local(&d, &mut text, find, broken, 1);
    }
    assert_eq!(d.diagnostics().len(), 3);
    for (find, fixed) in [
        ("after d1, \n", "after d1, 1w\n"),
        ("r1, , 3d", "r1, 2026-12-01, 3d"),
        ("after,", "after r1,"),
    ] {
        d = local(&d, &mut text, find, fixed, 1);
    }
    assert_eq!(d.diagnostics(), []);
    assert_eq!(text, u(PLAN));
}
#[test]
fn a_section_change_moves_only_its_tasks() {
    let text = u(PLAN);
    let d = Document::new(Mermaid, &text);
    // Every edit parses one line at most. The tree moves the tasks below it.
    let renamed = local(&d, &mut text.clone(), "section Build", "section Ship", 1);
    assert_eq!(renamed.green().child_count(), d.green().child_count());
    let removed = local(&d, &mut text.clone(), "  section Build\n", "", 0);
    assert_eq!(removed.green().child_count(), d.green().child_count() - 1);
    let split = lines_before(&d, &mut text.clone(), "    Draft", "  section Review\n");
    assert_eq!(split.green().child_count(), d.green().child_count() + 1);
}
#[test]
fn each_directive_is_one_line_wherever_it_is() {
    for (keyword, value, changed) in [
        ("title", "Roadmap", "Launch"),
        ("dateFormat", "DD-MM-YYYY", "YYYY"),
        ("axisFormat", "%Y-%m", "%d"),
        ("tickInterval", "1week", "1day"),
        ("todayMarker", "off", "stroke-width:5px"),
        ("excludes", "weekends", "2026-12-25"),
        ("includes", "2026-12-26", "2026-12-27"),
        ("weekday", "monday", "friday"),
        ("weekend", "friday", "saturday"),
        ("inclusiveEndDates", "", ""),
    ] {
        let mut text = u(PLAN);
        let mut d = Document::new(Mermaid, &text);
        let line = |value: &str| format!("  {keyword} {value}").trim_end().to_owned() + "\n";
        // Once before the tasks and once after them.
        d = lines_before(&d, &mut text, "  section Design", &line(value));
        let end = text.len();
        d = shared(&d, &mut text, end..end, &line(value), 1);
        assert_eq!(d.diagnostics(), [], "{keyword}");
        if value != changed {
            for _ in 0..2 {
                let (find, insert) = (format!("{keyword} {value}"), format!("{keyword} {changed}"));
                d = local(&d, &mut text, &find, &insert, 1);
            }
        }
        for _ in 0..2 {
            d = local(&d, &mut text, &line(changed), "", 0);
        }
        assert_eq!(text, u(PLAN), "{keyword}");
    }
}
#[test]
fn editing_a_comment_shares_every_task() {
    let mut text = u(PLAN);
    let d = Document::new(Mermaid, &text);
    local(&d, &mut text, "60%", "75%", 1);
}

#[test]
fn frontmatter_delimiters_accept_mermaid_whitespace() {
    use textify_mermaid::MermaidSyntax::{Delimiter, Header, Item};
    let mut text = u("--- \ntitle: plan\n--- \nmindmap\nroot");
    let mut d = Document::new(Mermaid, &text);
    for space in [0xa0, 32] {
        for row in [2, 0] {
            let at = d.line(row).unwrap().0 + 3;
            d = replace(&d, &mut text, at..at + 1, &[space]);
            assert_eq!(d.line(row).unwrap().1.syntax.kind, Delimiter);
            assert_eq!(d.line(3).unwrap().1.syntax.kind, Header);
            assert_eq!(d.line(4).unwrap().1.syntax.kind, Item);
            assert!(d.diagnostics().is_empty());
        }
    }
}

#[test]
fn a_comment_after_whitespace_leaves_every_topic_alone() {
    use textify_mermaid::{MermaidSyntax, MermaidToken};
    let mut text = u("mindmap\nroot\n  a\n %% note\n    b");
    let mut d = Document::new(Mermaid, &text);
    let at = d.line(3).unwrap().0;
    for comment in ["\u{a0}%% note", "\u{a0}%% [foo", " %% [foo"] {
        d = shared(&d, &mut text, at..at + 8, comment, 1);
        let row = d.line(3).unwrap().1;
        assert_eq!(row.syntax.kind, MermaidSyntax::Trivia);
        assert_eq!(row.syntax.level, 1);
        let token = row.tokens.iter().nth(1).unwrap();
        assert_eq!((token.kind, token.width), (MermaidToken::Comment, 7));
        assert!(d.diagnostics().is_empty());
    }
}

fn parent_start(d: &Document<Mermaid>, row: usize) -> usize {
    let token = d.red().token_at(d.line(row).unwrap().0).unwrap();
    let branch = token.parent().unwrap().parent().unwrap();
    branch.parent().unwrap().range().start
}

#[test]
fn a_directive_preserves_the_topic_and_its_children() {
    use textify_mermaid::MermaidSyntax::{Item, Trivia};
    let mut text = u("mindmap\nroot\n  a\n%% note\n    b");
    let d = Document::new(Mermaid, &text);
    let comment = local(&d, &mut text, "%% note", "%%{}", 1);
    assert_eq!(parent_start(&comment, 4), comment.line(2).unwrap().0);
    let d = local(
        &comment,
        &mut text,
        "%%{}",
        "%%{init: {\n \"theme\": \"dark\"\n}}%%",
        3,
    );
    assert_eq!(parent_start(&d, 6), d.line(2).unwrap().0);
    let changed = local(&d, &mut text, "dark", "light", 1);
    let open = local(&changed, &mut text, "}}%%", "}}%", 2);
    assert_eq!(open.line(6).unwrap().1.syntax.kind, Trivia);
    assert!(open.diagnostics().is_empty());
    let fixed = local(&open, &mut text, "}}%", "}}%%", 2);
    assert_eq!(fixed.line(6).unwrap().1.syntax.kind, Item);
    assert_eq!(parent_start(&fixed, 6), fixed.line(2).unwrap().0);
    assert!(fixed.diagnostics().is_empty());
    let two = local(&fixed, &mut text, "}}%%", "}}%% %%{init: {\n}}%%", 2);
    assert_eq!(parent_start(&two, 7), two.line(2).unwrap().0);
}

#[test]
fn a_directive_can_follow_a_word_without_a_closer() {
    for settings in [
        "%%{wrap: true}%% %%{init: {\n \"theme\": \"dark\"\n}}%%",
        "%%{wrap:\ntrue}%% %%{}",
    ] {
        let mut text = u(&format!("mindmap\nroot\n  a\n{settings}\n    b"));
        let pair = Document::new(Mermaid, &text);
        let child = pair.line_count() - 1;
        let implicit = local(&pair, &mut text, "true}%%", "true", 1);
        assert_eq!(parent_start(&implicit, child), implicit.line(2).unwrap().0);
        let restored = local(&implicit, &mut text, "true", "true}%%", 1);
        assert_eq!(parent_start(&restored, child), restored.line(2).unwrap().0);
    }
}

#[test]
fn a_gantt_comment_can_follow_a_word_without_a_closer() {
    use textify_mermaid::MermaidSyntax::{Task, Trivia};
    let mut text = u("gantt\n%%{wrap:\ntrue }%% % note\nTask :2026-01-01, 1d");
    let d = Document::new(Mermaid, &text);
    let implicit = local(&d, &mut text, "}%% ", "", 1);
    let word = local(&implicit, &mut text, "% note", "note", 1);
    assert_eq!(word.diagnostics().len(), 1);
    let comment = local(&word, &mut text, "note", "% note", 1);
    let restored = local(&comment, &mut text, "% note", "}%% % note", 1);
    for chart in [&d, &implicit, &comment, &restored] {
        assert!(chart.diagnostics().is_empty());
        assert_eq!(chart.line(2).unwrap().1.syntax.kind, Trivia);
        assert_eq!(chart.line(3).unwrap().1.syntax.kind, Task);
    }
}

#[test]
fn a_directive_leaves_the_outer_closer_visible() {
    use textify_mermaid::MermaidSyntax::Item;
    for (start, end) in [
        ("a[\"start", "end\"]"),
        ("a[\"`start", "end`\"]"),
        ("::icon(fa", "end)"),
    ] {
        let mut text = u(&format!(
            "mindmap\nroot\n  {start}\n%%{{init:\n{end}\n    b"
        ));
        let mut d = Document::new(Mermaid, &text);
        assert!(d.diagnostics().is_empty(), "{start}");
        let at = text.len();
        d = replace(&d, &mut text, at..at, &u("\n%%{init: {}}%%\n    c"));
        let from = d.line(3).unwrap().0;
        let mut width = "%%{init:".len();
        for prefix in [
            "%%{init: dark",
            "%%{init",
            "%%{}",
            "%%{init:",
            "%%{init: {\u{2028}",
            "%%{init: {\n\u{2029}",
            "%%{init: dark\n}%%",
            "%%{\n init\n :\n {\n \"theme\": \"dark\"\n}}%%",
            "%%{init: {}}%%",
        ] {
            let insert = u(prefix);
            d = replace(&d, &mut text, from..from + width, &insert);
            width = insert.len();
            assert!(d.diagnostics().is_empty(), "{start} {prefix}");
            let child = d.line_count() - 3;
            assert_eq!(d.line(child).unwrap().1.syntax.kind, Item, "{prefix}");
        }
    }
}

#[test]
fn a_comment_brace_keeps_the_gantt_description_open() {
    use textify_mermaid::MermaidSyntax::{Task, Trivia};
    let mut text = u("gantt\naccDescr {\nbegin\n%% comment\nend\n}\nTask :2026-01-01, 1d");
    let d = Document::new(Mermaid, &text);
    let added = local(&d, &mut text, "comment", "comment }", 1);
    let indented = local(&added, &mut text, "%% comment }", "  %%}", 1);
    let removed = local(&indented, &mut text, "%%}", "%%", 1);
    for chart in [&added, &indented, &removed] {
        assert!(chart.diagnostics().is_empty());
        assert_eq!(chart.line(4).unwrap().1.syntax.kind, Trivia);
        assert_eq!(chart.line(6).unwrap().1.syntax.kind, Task);
    }
}

#[test]
fn an_inline_directive_keeps_the_children_of_its_topic() {
    use textify_mermaid::MermaidSyntax::{Item, Trivia};
    for (start, end) in [
        ("a ", ""),
        ("a[x] ", ""),
        ("a :::hot ", ""),
        ("a %% note ", ""),
        ("a ", " ~~~"),
        ("a[\"x ", "\"]"),
        ("a[\"`x ", " y`\"]"),
    ] {
        let mut text = u(&format!(
            "mindmap\nroot\n  {start}%%{{init: {{\n \"theme\": \"dark\"\n}}}}%%{end}\n    b"
        ));
        let d = Document::new(Mermaid, &text);
        let broken = local(&d, &mut text, "%%{init", "%{init", 3);
        let fixed = local(&broken, &mut text, "%{init", "%%{init", 3);
        let open = local(&fixed, &mut text, "}}%%", "}}%", 2);
        assert_eq!(open.line(5).unwrap().1.syntax.kind, Trivia, "{start}");
        let closed = local(&open, &mut text, "}}%", "}}%%", 2);
        for d in [&d, &fixed, &closed] {
            assert!(d.diagnostics().is_empty(), "{start}");
            assert_eq!(d.line(2).unwrap().1.syntax.kind, Item, "{start}");
            assert_eq!(d.line(3).unwrap().1.syntax.kind, Trivia, "{start}");
            assert_eq!(d.line(4).unwrap().1.syntax.kind, Trivia, "{start}");
            assert_eq!(parent_start(d, 5), d.line(2).unwrap().0, "{start}");
        }
    }
}

#[test]
fn settings_cannot_finish_an_open_construct() {
    use textify_mermaid::MermaidSyntax::{Item, Task, Trivia};
    use textify_mermaid::MermaidToken::Comment;
    let settings = "  %%{init: {\r\n   \"themeVariables\": {\"fontFamily\": \"X) [Y\"}\r\n  }}%%";
    for (start, end, next) in [
        ("mindmap\nroot\n  a[\"start", "end\"]\n    b", Item),
        ("mindmap\nroot\n  ::icon(fa", "end)\n  a", Item),
        ("gantt\naccDescr {\nfirst", "last\n}\nTask :1d", Task),
    ] {
        let mut text = u(&format!("{start}\n{settings}\r\n{end}"));
        let d = Document::new(Mermaid, &text);
        assert!(d.diagnostics().is_empty(), "{start}");
        for (i, line) in settings.lines().enumerate() {
            let row = d.line(3 + i).unwrap().1;
            assert_eq!(row.syntax.kind, Trivia);
            let comment = row.tokens.iter().find(|t| t.kind == Comment).unwrap();
            let expected = if i == 0 { line.trim_start() } else { line };
            assert_eq!(comment.width, expected.encode_utf16().count());
        }
        let last = d.line_count() - 1;
        assert_eq!(d.line(6).unwrap().1.syntax.kind, Trivia);
        assert_eq!(d.line(last).unwrap().1.syntax.kind, next);
        let at = d.line(3).unwrap().0 + "  %%".len();
        let broken = replace(&d, &mut text, at..at + 1, &[]);
        let fixed = replace(&broken, &mut text, at..at, &u("{"));
        assert!(fixed.diagnostics().is_empty());
    }
}

#[test]
fn broken_topics_keep_their_children_until_indentation_changes() {
    let mut text = u("mindmap\nroot\n  a[Docs]\n    b[API]\n  c[Demo]\n    d\n  e[F]\n    g\n");
    let mut d = Document::new(Mermaid, &text);
    let a = d.line(2).unwrap().0;
    for (old, new, errors) in [
        ("Docs]", "Docs", 1),
        ("Docs", "Doc", 1),
        ("Doc", "Documentation", 1),
        ("Demo]", "Demo", 2),
        ("F]", "F", 3),
        ("Demo", "Demo]", 2),
        ("Documentation", "Documentation]", 1),
        ("F", "F]", 0),
    ] {
        d = local(&d, &mut text, old, new, 1);
        assert_eq!(d.diagnostics().len(), errors);
        for i in [3, 5, 7] {
            assert_eq!(parent_start(&d, i), d.line(i - 1).unwrap().0);
        }
    }
    d = local(&d, &mut text, "Documentation]", "Docs", 1);
    d = local(&d, &mut text, "    b", "  b", 1);
    assert_eq!(parent_start(&d, 3), d.line(1).unwrap().0);
    d = local(&d, &mut text, "  b", "    b", 1);
    assert_eq!(parent_start(&d, 3), a);
}

#[test]
fn topic_edits_share_distant_branches() {
    let text = u("mindmap\nroot\n  a[Docs\n    b\n  c[Demo]\n    d\n  e[Other]\n");
    let d = Document::new(Mermaid, &text);
    assert_eq!(d.diagnostics().len(), 1);
    // The first edit is in a healthy topic, the second in the broken one.
    for (old, new, others) in [("Other", "Last", [1, 2]), ("Docs", "Dogs", [2, 3])] {
        let edited = local(&d, &mut text.clone(), old, new, 1);
        assert_eq!(edited.diagnostics(), d.diagnostics());
        for i in others {
            let branch =
                |doc: &Document<Mermaid>| doc.green().child(1).unwrap().1.child(i).unwrap().1;
            assert!(branch(&d).shares(&branch(&edited)), "{old}, branch {i}");
        }
    }
}

#[test]
fn typing_shapes_before_children_and_inserting_line_breaks() {
    for shape in [
        "a[Docs]",
        "a((Docs))",
        "a(Docs)",
        "a{{Docs}}",
        "a)Docs(",
        "a))Docs((",
        "a(-Docs-)",
        "-)Docs(-",
    ] {
        let mut text = u("mindmap\r\nroot\r\n\t\r\n\t\tchild\r\n");
        let mut d = Document::new(Mermaid, &text);
        let at = d.line(2).unwrap().0 + 1;
        for (i, c) in u(shape).into_iter().enumerate() {
            d = replace(&d, &mut text, at + i..at + i, &[c]);
            assert_eq!(parent_start(&d, 3), at - 1, "{shape} at {i}");
        }
        assert!(d.diagnostics().is_empty());
        let end = at + shape.len();
        d = replace(&d, &mut text, end..end, &u("\r\n"));
        assert_eq!(parent_start(&d, 4), at - 1);
        d = replace(&d, &mut text, end..end + 2, &[]);
        for i in (at..end).rev() {
            d = replace(&d, &mut text, i..i + 1, &[]);
        }
    }
}

#[test]
fn typing_frontmatter_above_an_existing_map() {
    let mut text = u("mindmap\nroot\n  🧪\n");
    let mut d = Document::new(Mermaid, &text);
    let front = u("---\ntitle: ok\n---\n");
    for (i, &c) in front.iter().enumerate() {
        d = replace(&d, &mut text, i..i, &[c]);
        if i == 3 {
            assert_eq!(d.diagnostics()[0].range, d.width()..d.width());
        }
    }
    assert!(d.diagnostics().is_empty());
    for i in (0..front.len()).rev() {
        d = replace(&d, &mut text, i..i + 1, &[]);
    }
    assert!(d.diagnostics().is_empty());
}

#[test]
fn changing_a_terminator_invalidates_only_the_affected_suffix() {
    for (start, end) in [("a[\"", "\"]"), ("a[\"`", "`\"]"), ("::icon(", ")")] {
        let mut text = u(&format!(
            "mindmap\nroot\n  {start}first\nlast{end}\n    child\n  sibling"
        ));
        let d = Document::new(Mermaid, &text);
        let open = local(&d, &mut text, &format!("last{end}"), "last", 3);
        assert_eq!(open.diagnostics()[0].range, open.width()..open.width());
        let typed = local(&open, &mut text, "last", "further", 1);
        let repaired = local(&typed, &mut text, "further", &format!("last{end}"), 3);
        assert!(repaired.diagnostics().is_empty());
        assert!(d.diagnostics().is_empty());
    }
}

#[test]
fn decorations_do_not_disturb_deep_nesting() {
    let mut text = u("mindmap\nroot");
    let mut d = Document::new(Mermaid, &text);
    for i in 1..=64 {
        let at = text.len();
        d = replace(
            &d,
            &mut text,
            at..at,
            &u(&format!("\n{}topic[", "\t".repeat(i))),
        );
        assert_eq!(parent_start(&d, i + 1), d.line(i).unwrap().0);
    }
    for c in u("\n::icon(fa)\n:::red\n\n%% note\n") {
        let at = text.len();
        d = replace(&d, &mut text, at..at, &[c]);
    }
    for level in [65, 64] {
        for c in u(&format!("{}é[🧪]\n", "\t".repeat(level))) {
            let at = text.len();
            d = replace(&d, &mut text, at..at, &[c]);
        }
        assert_eq!(
            parent_start(&d, d.line_count() - 1),
            d.line(level).unwrap().0
        );
    }
    assert_eq!(d.diagnostics().len(), 64);
}

#[test]
fn dashes_in_a_value_do_not_hide_the_diagram() {
    let mut text = u("---\ntitle: x--y\rfoo: bar\n---\nmindmap\nroot\n  a[x]");
    let d = Document::new(Mermaid, &text);
    let edited = local(&d, &mut text, "--y", "---y", 1);
    assert_eq!(parent_start(&edited, 5), edited.line(4).unwrap().0);
}

#[test]
fn empty_icons_leave_the_following_statement_in_charge() {
    use textify_mermaid::MermaidSyntax::{Directive, Item};
    let mut text = u("mindmap\nroot\n  :::hot\n    b");
    let mut d = Document::new(Mermaid, &text);
    let mut previous = "  :::hot";
    for (line, kind, level) in [
        ("  ::icon():::hot", Directive, 2),
        ("  ::icon()::icon(fa)", Directive, 2),
        ("  ::icon()::icon()", Directive, 2),
        ("  ::icon()%done", Item, 2),
        ("  ::icon()%% note", Directive, 2),
        ("::icon()  a[Docs]", Item, 2),
        ("::ICON()::icon()\ta[Docs]", Item, 1),
        ("::icon()  ::icon()a[Docs]", Item, 2),
        ("::icon()  :::hot", Directive, 2),
    ] {
        d = local(&d, &mut text, previous, line, 1);
        previous = line;
        let row = d.line(2).unwrap().1;
        assert_eq!((row.syntax.kind, row.syntax.level), (kind, level), "{line}");
        let parent = if kind == Item { 2 } else { 1 };
        assert_eq!(parent_start(&d, 3), d.line(parent).unwrap().0);
        assert!(d.diagnostics().is_empty(), "{line}");
    }
}

#[test]
fn deleting_a_closer_preserves_the_comment_and_insertion_point() {
    use textify_mermaid::MermaidToken::{Comment, MissingClose};
    for (topic, closer, icons) in [
        ("a[\"🧪\"]", "]", ""),
        ("a[\"`two\nlines`\"]", "]", ""),
        ("a{{Docs}}", "}", ""),
        ("a{{\"Docs\"}}", "}", ""),
        ("a[\"Docs\"]", "]", "::icon()"),
        ("a{{Docs}}", "}", "::icon()::ICON()"),
    ] {
        let mut text = u(&format!("mindmap\nroot\n  {topic}"));
        let at = text.len() - 1;
        text.extend(u(&format!("{icons} %% [status:: draft]\n    b")));
        let d = Document::new(Mermaid, &text);
        let broken = shared(&d, &mut text, at..at + 1, "", 1);
        let errors = broken.diagnostics();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].kind, MissingClose);
        assert_eq!(errors[0].range, at..at);
        let start = at + icons.len() + 1;
        let comment = broken.red().token_at(start).unwrap();
        assert_eq!(comment.green().kind(), textify_syntax::Kind::Token(Comment));
        assert_eq!(comment.range(), start..start + "%% [status:: draft]".len());
        assert_eq!(
            parent_start(&broken, broken.line_count() - 1),
            d.line(2).unwrap().0
        );
        let fixed = shared(&broken, &mut text, at..at, closer, 1);
        assert!(fixed.diagnostics().is_empty());
    }
}

#[test]
fn prefixes_and_attributes_keep_the_continuation_under_its_topic() {
    use textify_mermaid::MermaidSyntax::Trivia;
    for label in [
        "a[\"<b title=\"abc\"\n  \"] %% >",
        "a[\"<b title=\"(%%)\">Docs</b>\n  more (detail)\"]",
        "a[\"<b title=\"] %% note\n  more [x]\">Docs</b>\"]",
        "::icon()::icon()a[\"one\n  part [x]\"]",
        "a[\"\"\"one\n  part [x]\"]",
        "a[\"``\"\"one\n  part [x]\"]",
        "a[\"<a href=\"book\">Docs</a>\n  more (detail)\"]",
        "a[\"<b\n title=\"(ok)\">Docs</b>\"]",
        "a[\"<b title=\"(ok)\n  hi\">Docs</b>\"]",
        "a[\"<b title=\"]\n  hi [x]\">Docs</b>\"]",
    ] {
        let mut text = u("mindmap\nroot\n  a[Docs]\n    b");
        let d = Document::new(Mermaid, &text);
        let edited = local(&d, &mut text, "a[Docs]", label, 2);
        assert_eq!(edited.line(3).unwrap().1.syntax.kind, Trivia, "{label}");
        assert_eq!(parent_start(&edited, 4), edited.line(2).unwrap().0);
        assert!(edited.diagnostics().is_empty(), "{label}");
        local(&edited, &mut text, label, "a[Docs]", 1);
    }
}

#[test]
fn a_later_quote_does_not_confirm_an_unfinished_tag() {
    let mut text = u("mindmap\nroot\n  a[\"<b title=\"]\n    b[API]\n  Notes draft");
    let mut d = Document::new(Mermaid, &text);
    for (old, new, parsed) in [
        ("draft", "\"draft", 1),
        ("\"draft", "\"draft\"", 1),
        ("\"draft\"", "draft", 1),
        ("<b title=", "Docs", 3),
    ] {
        d = local(&d, &mut text, old, new, parsed);
        assert!(d.diagnostics().is_empty(), "{new}");
    }
    assert_eq!(parent_start(&d, 3), d.line(2).unwrap().0);
    assert_eq!(parent_start(&d, 4), d.line(1).unwrap().0);
}
