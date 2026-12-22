//! Gantt charts. Each source was checked with Mermaid 11.17.2: parsed, and
//! its tasks compiled.
use MermaidSyntax::{Directive, Error, Header, Section, Task, Trivia};
use MermaidToken::*;
use textify_mermaid::{Mermaid, MermaidSyntax, MermaidToken};
use textify_syntax::{Document, Kind};

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn gantt(body: &str) -> Document<Mermaid> {
    Document::new(Mermaid, &u(&format!("gantt\n{body}")))
}
/// The kind of each line after the header.
fn kinds(body: &str) -> Vec<MermaidSyntax> {
    let d = gantt(body);
    (1..d.line_count())
        .map(|i| d.line(i).unwrap().1.syntax.kind)
        .collect()
}
/// The tokens of the first line after the header, without its line ending.
fn tokens(line: &str) -> String {
    let d = gantt(line);
    let row = d.line(1).unwrap().1;
    let mut at = 0;
    let mut out = vec![];
    for t in row.tokens.iter() {
        let piece = String::from_utf16_lossy(&row.source[at..at + t.width]);
        at += t.width;
        if t.kind != Eol {
            out.push(format!("{:?}({piece})", t.kind))
        }
    }
    out.join(" ")
}
/// The kinds of the errors in a chart.
fn errors(body: &str) -> Vec<MermaidToken> {
    gantt(body).diagnostics().iter().map(|d| d.kind).collect()
}

#[test]
fn settings_do_not_create_tasks() {
    assert_eq!(kinds("%%{}\nTask :2026-01-01, 1d"), [Trivia, Task]);
    assert_eq!(
        kinds("%%{wrap:\ntrue %%{}\nTask :2026-01-01, 1d"),
        [Trivia, Trivia, Task]
    );
    let settings = "%%{init: {\n \"theme\": \"dark\"\n}}%%\nTask :2026-01-01, 1d";
    for prefix in ["", "%%{wrap: true "] {
        let chart = gantt(&format!("{prefix}{settings}"));
        assert!(chart.diagnostics().is_empty());
        for i in 1..=3 {
            assert_eq!(chart.line(i).unwrap().1.syntax.kind, Trivia);
        }
        assert_eq!(chart.line(4).unwrap().1.syntax.kind, Task);
    }
}

#[test]
fn a_comment_can_follow_a_split_directive_argument() {
    let after = |line: &str| format!("%%{{wrap:\n{line}\nTask :2026-01-01, 1d");
    for line in [
        "true % note",
        "true% note",
        "true x% note",
        "true %{ note",
        "true % a : b",
        "true }%% % note",
        "true }%% %% note",
    ] {
        assert_eq!(kinds(&after(line)), [Trivia, Trivia, Task], "{line}");
        assert_eq!(errors(&after(line)), [], "{line}");
    }
    assert_eq!(
        kinds(&after("true\n%% note")),
        [Trivia, Trivia, Trivia, Task]
    );
    // Mermaid rejects these charts.
    for line in ["true word", "true }% note", "true a b% note"] {
        assert_eq!(errors(&after(line)), [MissingColon], "{line}");
    }
}

#[test]
fn an_inline_directive_creates_no_tasks() {
    let settings = "%%{init: {\n \"theme\": \"dark\"\n}}%%";
    for (start, kind) in [
        ("A :2026-01-01, 1d", Task),
        ("section S", Section),
        ("title Plan", Directive),
        ("weekday monday", Directive),
        ("% note", Trivia),
        ("%%{wrap: true}%% note", Trivia),
    ] {
        let body = format!("{start} {settings}\nB :2026-01-01, 1d");
        assert_eq!(kinds(&body), [kind, Trivia, Trivia, Task], "{start}");
        assert_eq!(errors(&body), [], "{start}");
    }
    assert_eq!(
        tokens(&format!("A :a1, 1d {settings}")),
        "Name(A) Space( ) Colon(:) Start(a1) Comma(,) Space( ) End(1d) Space( ) Comment(%%{init: {)"
    );
    // The brace after the closer still ends the description.
    let body = format!("accDescr {{\nx {settings} }}\nB :2026-01-01, 1d");
    assert_eq!(kinds(&body), [Trivia, Trivia, Trivia, Trivia, Task]);
    // Hidden text after the closer cannot open a description.
    let body = format!("% note {settings} accDescr {{\nB :2026-01-01, 1d");
    assert_eq!(kinds(&body), [Trivia, Trivia, Trivia, Task]);
    for head in [
        format!("gantt {settings}"),
        format!("%% c {settings} {settings}\ngantt"),
        "%%{init: {}}%% %%{wrap: true\ngantt".into(),
        "%%{init: {}}%% %%{wrap: true\n}%%\ngantt".into(),
    ] {
        let d = Document::new(Mermaid, &u(&format!("{head}\nB :2026-01-01, 1d")));
        assert_eq!(
            d.line(d.line_count() - 1).unwrap().1.syntax.kind,
            Task,
            "{head}"
        );
    }
    // A directive that closes on its line stays part of the text around it.
    assert_eq!(errors("A :2026-01-01, 1d %%{init: {}}%%\nB :1d"), []);
}

#[test]
fn the_header_selects_the_grammar() {
    let body = "  title A\n  section S\n  T :a1, 2026-12-01, 3d\n";
    assert_eq!(kinds(body), [Directive, Section, Task]);
    let d = Document::new(Mermaid, &u(&format!("%% c\n\ngantt  \n{body}")));
    assert_eq!(d.line(2).unwrap().1.syntax.kind, Header);
    assert_eq!(d.line(3).unwrap().1.syntax.kind, Directive);
    // Mermaid needs `gantt` in lower case. It also reads statements after it
    // on the same line, which Textify keeps as text.
    for header in ["Gantt", "ganttx", "gantt title A"] {
        let d = Document::new(Mermaid, &u(&format!("{header}\n{body}")));
        assert!((1..d.line_count()).all(|i| d.line(i).unwrap().1.syntax.kind == Trivia));
    }
}
#[test]
fn a_task_has_a_token_for_each_part() {
    assert_eq!(
        tokens("  Design :active, a1, 2026-12-01, 3d"),
        "Indent(  ) Name(Design) Space( ) Colon(:) Tag(active) Comma(,) Space( ) Id(a1) \
         Comma(,) Space( ) Start(2026-12-01) Comma(,) Space( ) End(3d)"
    );
    // Names and fields leave out the space around them.
    assert_eq!(
        tokens("Design   :  crit ,  a1 , 3d  "),
        "Name(Design) Space(   ) Colon(:) Space(  ) Tag(crit) Space( ) Comma(,) Space(  ) \
         Start(a1) Space( ) Comma(,) Space( ) End(3d) Space(  )"
    );
    // The name ends at the first colon. What follows is data.
    assert_eq!(
        tokens("A: part :a1, 2026-12-01, 2d"),
        "Name(A) Colon(:) Space( ) Id(part :a1) Comma(,) Space( ) Start(2026-12-01) \
         Comma(,) Space( ) End(2d)"
    );
}
#[test]
fn the_number_of_fields_decides_their_roles() {
    assert_eq!(tokens("T :3d"), "Name(T) Space( ) Colon(:) End(3d)");
    assert_eq!(
        tokens("T :2026-12-01, 3d"),
        "Name(T) Space( ) Colon(:) Start(2026-12-01) Comma(,) Space( ) End(3d)"
    );
    // Tags come first, in any order, and are counted apart.
    assert_eq!(
        tokens("T :done,crit,milestone, 0d"),
        "Name(T) Space( ) Colon(:) Tag(done) Comma(,) Tag(crit) Comma(,) Tag(milestone) \
         Comma(,) Space( ) End(0d)"
    );
    // A tag in another case is a field, as in Mermaid.
    assert_eq!(
        tokens("T :Active, 2026-12-01, 3d"),
        "Name(T) Space( ) Colon(:) Id(Active) Comma(,) Space( ) Start(2026-12-01) Comma(,) \
         Space( ) End(3d)"
    );
    // A comment after the data is part of the end, as in Mermaid.
    assert_eq!(
        tokens("A :2026-12-01, 2d %% note"),
        "Name(A) Space( ) Colon(:) Start(2026-12-01) Comma(,) Space( ) End(2d %% note)"
    );
}
#[test]
fn after_and_until_name_other_tasks() {
    assert_eq!(
        tokens("C :c1, after a1 b1, until d1"),
        "Name(C) Space( ) Colon(:) Id(c1) Comma(,) Space( ) Keyword(after) Space( ) \
         Reference(a1) Space( ) Reference(b1) Comma(,) Space( ) Keyword(until) Space( ) \
         Reference(d1)"
    );
    // Only the start reads `after`, and only the end reads `until`.
    assert_eq!(
        tokens("C :until d1, after a1"),
        "Name(C) Space( ) Colon(:) Start(until d1) Comma(,) Space( ) End(after a1)"
    );
    assert_eq!(
        tokens("C :afterwards, 1d"),
        "Name(C) Space( ) Colon(:) Start(afterwards) Comma(,) Space( ) End(1d)"
    );
    // A task nobody defined is valid syntax.
    assert_eq!(errors("Design :a1, after zzz, 3d\n"), []);
    // Mermaid follows ASCII words and hyphens, and ignores the rest of the field.
    assert_eq!(
        tokens("C :c1, after a.b, until d-1 %% x"),
        "Name(C) Space( ) Colon(:) Id(c1) Comma(,) Space( ) Keyword(after) Space( ) \
         Reference(a) Start(.b) Comma(,) Space( ) Keyword(until) Space( ) Reference(d-1) \
         Space( ) End(%% x)"
    );
    assert_eq!(errors("C :c1, after 设计, 1d\n"), [MissingTarget]);
}
#[test]
fn a_directive_has_a_keyword_and_a_value() {
    for (line, keyword, value) in [
        ("dateFormat YYYY-MM-DD", "dateFormat", "YYYY-MM-DD"),
        ("axisFormat %Y-%m-%d", "axisFormat", "%Y-%m-%d"),
        ("tickInterval 1week", "tickInterval", "1week"),
        (
            "todayMarker stroke-width:5px",
            "todayMarker",
            "stroke-width:5px",
        ),
        ("excludes weekends", "excludes", "weekends"),
        ("includes 2026-12-26", "includes", "2026-12-26"),
        ("weekday monday", "weekday", "monday"),
        ("weekend friday", "weekend", "friday"),
        ("title A # B; C", "title", "A # B; C"),
        ("DATEFORMAT YYYY", "DATEFORMAT", "YYYY"),
    ] {
        assert_eq!(
            tokens(line),
            format!("Keyword({keyword}) Space( ) Value({value})"),
            "{line:?}"
        );
        assert_eq!(kinds(line), [Directive]);
    }
    for line in ["inclusiveEndDates", "topAxis"] {
        assert_eq!(tokens(line), format!("Keyword({line})"));
    }
    assert_eq!(
        tokens("  section Design and build  "),
        "Indent(  ) Section(section) Space( ) Value(Design and build) Space(  )"
    );
    // A keyword wins over a task name, whatever its case.
    assert_eq!(kinds("Title page :2026-12-01, 1d"), [Directive]);
    // Directives can come after the tasks, and repeat.
    assert_eq!(
        kinds("T :1d\nexcludes weekends\nexcludes 2026-12-25\n"),
        [Task, Directive, Directive]
    );
}
#[test]
fn lines_textify_does_not_read_are_text() {
    let body = "%% note\n% note\nclick t1 href \"https://example.com\"\naccTitle: A\n\
                accDescr: B\naccDescr {\nT :1d\nmore\n}\nT :1d\n";
    assert_eq!(
        kinds(body),
        [
            Trivia, Trivia, Trivia, Trivia, Trivia, Trivia, Trivia, Trivia, Trivia, Task
        ]
    );
    assert_eq!(errors(body), []);
}
#[test]
fn a_percent_sign_in_description_text_does_not_hide_the_closing_brace() {
    for end in ["% comment }", "text %% }", "%%{}"] {
        let body = format!("accDescr {{\nbegin\n{end}\nTask :2026-01-01, 1d");
        assert_eq!(kinds(&body), [Trivia, Trivia, Trivia, Task], "{end}");
    }
}

#[test]
fn a_section_holds_the_lines_below_it() {
    let d = gantt("A :1d\nsection S\nB :1d\n%% c\nexcludes weekends\nsection R\nC :1d\n");
    let root = d.green();
    let kinds: Vec<_> = (0..root.child_count())
        .map(|i| root.child(i).unwrap().1.kind())
        .collect();
    assert_eq!(
        kinds,
        [
            Kind::Node(Header),
            Kind::Node(Task),
            Kind::Branch,
            Kind::Branch
        ]
    );
    assert_eq!(root.child(2).unwrap().1.child_count(), 4);
    assert_eq!(root.child(3).unwrap().1.child_count(), 2);
}
#[test]
fn a_task_that_starts_oddly_stays_in_its_section() {
    // Mermaid names these tasks `# B` and `; C`, and skips the no-break space.
    let lines = "# B :1d\n; C :1d\n\u{a0}D :1d\n";
    assert_eq!(kinds(lines), [Task, Task, Task]);
    let d = gantt(&format!("section S\n{lines}E :1d\n"));
    assert_eq!(d.green().child_count(), 2);
    assert_eq!(d.green().child(1).unwrap().1.child_count(), 5);
}
#[test]
fn a_chart_mermaid_accepts_reports_nothing() {
    let chart = "  dateFormat YYYY-MM-DD\n  title Plan\n  excludes weekends\n  section Design\n\
                 \x20   Research :done, r1, 2026-12-01, 3d\n    Draft :active, d1, after r1, 5d\n\
                 \x20   Review :crit, milestone, 2026-12-10, 0d\n  section Build\n\
                 \x20   Build :b1, after d1 r1, 1w\n    Ship :until b1\n%% end\n";
    assert_eq!(errors(chart), []);
    assert_eq!(errors("\u{a0}\n\u{a0}title X\n"), []);
    assert_eq!(
        kinds(chart),
        [
            Directive, Directive, Directive, Section, Task, Task, Task, Section, Task, Task, Trivia
        ]
    );
}
#[test]
fn an_incomplete_task_keeps_what_it_has() {
    for (line, expected, kinds) in [
        // Mermaid rejects these.
        ("Design", "Name(Design) MissingColon()", &[MissingColon][..]),
        (
            "Design :",
            "Name(Design) Space( ) Colon(:) MissingEnd()",
            &[MissingEnd],
        ),
        (
            "Design :active",
            "Name(Design) Space( ) Colon(:) Tag(active) MissingEnd()",
            &[MissingEnd],
        ),
        (
            ":2026-12-01, 1d",
            "MissingName() Colon(:) Start(2026-12-01) Comma(,) Space( ) End(1d)",
            &[MissingName],
        ),
        (
            "Design :a1, , 3d",
            "Name(Design) Space( ) Colon(:) Id(a1) Comma(,) Space( ) MissingStart() Comma(,) \
             Space( ) End(3d)",
            &[MissingStart],
        ),
        (
            "Design :a1, after, 3d",
            "Name(Design) Space( ) Colon(:) Id(a1) Comma(,) Space( ) Keyword(after) \
             MissingTarget() Comma(,) Space( ) End(3d)",
            &[MissingTarget],
        ),
        (
            "Design :a1, b, 2026-12-01, 3d",
            "Name(Design) Space( ) Colon(:) Id(a1) Comma(,) Space( ) Start(b) Comma(,) \
             Space( ) End(2026-12-01) Unexpected(, 3d)",
            &[Unexpected],
        ),
        (
            "Design :a1, 2026-12-01, 3d,",
            "Name(Design) Space( ) Colon(:) Id(a1) Comma(,) Space( ) Start(2026-12-01) \
             Comma(,) Space( ) End(3d) Unexpected(,)",
            &[Unexpected],
        ),
        ("A :%x", "Name(A) Space( ) Unexpected(:%x)", &[Unexpected]),
        // Mermaid accepts these, with a field that has no value.
        (
            "Design :a1, 2026-12-01,",
            "Name(Design) Space( ) Colon(:) Id(a1) Comma(,) Space( ) Start(2026-12-01) \
             Comma(,) MissingEnd()",
            &[MissingEnd],
        ),
        (
            "Design : ",
            "Name(Design) Space( ) Colon(:) Space( ) MissingEnd()",
            &[MissingEnd],
        ),
        (
            "Design :, 2026-12-01, 3d",
            "Name(Design) Space( ) Colon(:) MissingId() Comma(,) Space( ) Start(2026-12-01) \
             Comma(,) Space( ) End(3d)",
            &[MissingId],
        ),
        (
            "Design :a1, 2026-12-01, until",
            "Name(Design) Space( ) Colon(:) Id(a1) Comma(,) Space( ) Start(2026-12-01) \
             Comma(,) Space( ) Keyword(until) MissingTarget()",
            &[MissingTarget],
        ),
    ] {
        assert_eq!(tokens(line), expected, "{line:?}");
        assert_eq!(errors(line), kinds, "{line:?}");
        assert_eq!(self::kinds(line), [Task], "{line:?}");
    }
}
#[test]
fn a_directive_without_a_value_reports_it() {
    for line in [
        "title",
        "section",
        "dateFormat",
        "excludes  ",
        "weekday",
        "weekend",
    ] {
        assert_eq!(errors(line), [MissingValue], "{line:?}");
    }
    // A day being typed keeps its keyword. With a colon, Mermaid reads a task.
    assert_eq!(
        tokens("weekday mon"),
        "Keyword(weekday) Space( ) Unexpected(mon)"
    );
    assert_eq!(kinds("weekday mon\nweekday :1d\n"), [Directive, Task]);
    assert_eq!(errors("weekday :1d\n"), []);
    assert_eq!(tokens("section"), "Section(section) MissingValue()");
    // Mermaid would read the next line as the value. Textify reads it alone.
    assert_eq!(kinds("section\nTask :1d\n"), [Section, Task]);
}
#[test]
fn semicolons_and_hashes_end_the_data() {
    assert_eq!(
        tokens("A :a1, 2026-12-01, 2d; B : 1d"),
        "Name(A) Space( ) Colon(:) Id(a1) Comma(,) Space( ) Start(2026-12-01) Comma(,) \
         Space( ) End(2d) Separator(;) Space( ) Name(B) Space( ) Colon(:) Space( ) End(1d)"
    );
    // Mermaid rejects these.
    assert_eq!(
        tokens("A :2d # note"),
        "Name(A) Space( ) Colon(:) End(2d) Space( ) Separator(#) Space( ) Name(note) \
         MissingColon()"
    );
    assert_eq!(
        tokens("A :2d;"),
        "Name(A) Space( ) Colon(:) End(2d) Unexpected(;)"
    );
    assert_eq!(
        tokens("axisFormat %Y # c"),
        "Keyword(axisFormat) Space( ) Value(%Y) Space( ) Separator(#) Space( ) Name(c) \
         MissingColon()"
    );
    assert_eq!(errors("inclusiveEndDates now"), [MissingColon]);
    // Mermaid skips a comment that starts right after the `;` or `#`.
    assert_eq!(
        tokens("A :1d;%x"),
        "Name(A) Space( ) Colon(:) End(1d) Comment(;%x)"
    );
    assert_eq!(errors("A :1d;%x\nB :1d#%% note\n"), []);
    // Or after a keyword with no value.
    assert_eq!(
        tokens("inclusiveEndDates %% note"),
        "Keyword(inclusiveEndDates) Space( ) Comment(%% note)"
    );
    assert_eq!(errors("weekday monday % note\nweekend friday x%y\n"), []);
    // At the start of a line, nothing ends there, so it is part of the name.
    assert_eq!(tokens("#1 :1d"), "Name(#1) Space( ) Colon(:) End(1d)");
    assert_eq!(errors("# :1d\n; :1d\ninclusiveEndDates #2 :1d\n"), []);
}
#[test]
fn text_mermaid_rejects_is_unexpected() {
    for line in [
        "Gantt work :2026-12-01, 1d",
        "2026-12-01 kickoff :2026-12-01, 1d",
        "accDescription C",
    ] {
        assert_eq!(errors(line), [Unexpected], "{line:?}");
        assert_eq!(kinds(line), [Error], "{line:?}");
    }
}
