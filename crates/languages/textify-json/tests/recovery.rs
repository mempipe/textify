//! Edits to documents that keep unresolved errors. Every result must match a
//! fresh parse. Where the errors are contained, the work must stay local too.
use std::{collections::BTreeSet, ops::Range};
use textify_json::{Document, Json, JsonNode, JsonToken, Node};
use textify_syntax::nested::{Kind, Mode};

const SIZES: [usize; 3] = [100, 1_000, 10_000];
/// Budgets for one edit. They don't grow with the document. An edit at a quote
/// or a bracket may need more than one try.
const MAX_SUBMITTED: usize = 128;
const MAX_AT_BRACKET: usize = 256;
const MAX_REPLACED: usize = 3;

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn compare(x: &Node, y: &Node) {
    assert_eq!(x.kind(), y.kind());
    assert_eq!(x.width(), y.width());
    assert_eq!(x.text(), y.text());
    assert_eq!(x.child_count(), y.child_count());
    for i in 0..x.child_count() {
        let (p, a) = x.child(i).unwrap();
        let (q, b) = y.child(i).unwrap();
        assert_eq!(p, q);
        compare(a, b);
    }
}
fn verify(d: &Document, text: &[u16]) {
    let fresh = Document::new(Json, text);
    assert_eq!(d.diagnostics(), fresh.diagnostics());
    assert_eq!(d.green().source(), text);
    let mut runs = Vec::new();
    d.visit_text(0..text.len(), &mut |s| runs.extend_from_slice(s))
        .unwrap();
    assert_eq!(runs, text);
    compare(d.green(), fresh.green());
}
fn json(n: usize) -> String {
    let items: Vec<_> = (0..n).map(|id| format!(r#"{{"id":{id},"v":1}}"#)).collect();
    format!("[{}]", items.join(","))
}

#[derive(Clone)]
struct Editor {
    doc: Document,
    text: Vec<u16>,
}
impl Editor {
    fn open(text: &str) -> Self {
        let text = u(text);
        let doc = Document::new(Json, &text);
        Self { doc, text }
    }
    /// The value of `v` in the object with this ID. Empty when it is missing.
    fn value(&self, id: usize) -> Range<usize> {
        let text = std::string::String::from_utf16(&self.text).unwrap();
        let object = text.find(&format!(r#"{{"id":{id},"#)).unwrap();
        let start = object + text[object..].find(r#""v":"#).unwrap() + 4;
        start..start + text[start..].find('}').unwrap()
    }
    fn objects(&self) -> Vec<Node> {
        let root = self.doc.green();
        let array = (0..root.child_count())
            .map(|i| root.child(i).unwrap().1)
            .find(|g| g.kind() == Kind::Node(JsonNode::Array));
        let Some(array) = array else { return vec![] };
        (0..array.child_count())
            .map(|i| array.child(i).unwrap().1)
            .filter(|g| g.kind() == Kind::Node(JsonNode::Object))
            .cloned()
            .collect()
    }
    /// Edit, and check the result and the previous snapshot.
    fn edit(&self, range: Range<usize>, insert: &str) -> Self {
        let insert = u(insert);
        let doc = self.doc.edit(range.clone(), &insert).unwrap();
        let mut text = self.text.clone();
        text.splice(range, insert);
        verify(&doc, &text);
        verify(&self.doc, &self.text);
        Self { doc, text }
    }
    /// The same, for an edit that must stay local.
    fn local(&self, range: Range<usize>, insert: &str) -> Self {
        self.within(MAX_SUBMITTED, range, insert)
    }
    fn within(&self, budget: usize, range: Range<usize>, insert: &str) -> Self {
        let next = self.edit(range, insert);
        let work = next.doc.work();
        assert_ne!(work.mode, Mode::Full);
        assert!(work.submitted <= budget, "{work:?}");
        // Objects keep their order, so the shared ones are a prefix and a suffix.
        let (old, new) = (self.objects(), next.objects());
        let shared = |(a, b): &(&Node, &Node)| a.shares(b);
        let before = old.iter().zip(&new).take_while(shared).count();
        let after = old
            .iter()
            .rev()
            .zip(new.iter().rev())
            .take_while(shared)
            .count();
        let replaced = new.len().saturating_sub(before + after);
        assert!(replaced <= MAX_REPLACED, "{replaced} objects replaced");
        next
    }
    fn missing(&self, ids: &[usize]) {
        let found: Vec<_> = self
            .doc
            .diagnostics()
            .iter()
            .map(|d| (d.kind, d.range.clone()))
            .collect();
        let expected: Vec<_> = ids
            .iter()
            .map(|&id| (JsonToken::MissingValue, self.value(id)))
            .collect();
        assert_eq!(found, expected);
    }
    fn error_count(&self, count: usize) {
        assert_eq!(self.doc.diagnostics().len(), count);
    }
}

#[test]
fn valid_document() {
    for n in SIZES {
        let e = Editor::open(&json(n));
        let next = e.local(e.value(n - 1), "2");
        assert_eq!(next.doc.work().submitted, 1);
        next.missing(&[]);
    }
}
/// The first attempt fails, because two values can't take the place of one.
/// The next is small, although the text it replaces isn't.
#[test]
fn long_value_becomes_two() {
    for n in SIZES {
        let long = format!(r#""{}""#, "x".repeat(20 * n));
        let e = Editor::open(&format!("[{long},{}", &json(n)[1..]));
        e.local(1..1 + long.len(), "1,2").missing(&[]);
    }
}
#[test]
fn error_that_stays() {
    for n in SIZES {
        let mut e = Editor::open(&json(n));
        e = e.local(e.value(0), "");
        e.missing(&[0]);
        for value in ["2", "3", "40", ""] {
            e = e.local(e.value(n - 1), value);
        }
        e.missing(&[0, n - 1]);
    }
}
#[test]
fn opened_invalid() {
    for n in SIZES {
        let mut e = Editor::open(&json(n).replacen(r#""v":1"#, r#""v":"#, 1));
        e.missing(&[0]);
        e = e.local(e.value(n - 1), "2");
        e.missing(&[0]);
        e = e.local(e.value(0), "1");
        e.missing(&[]);
    }
}
#[test]
fn error_in_the_middle() {
    for n in SIZES {
        let e = Editor::open(&json(n));
        let e = e.local(e.value(n / 2), "");
        e.local(e.value(0), "2").missing(&[n / 2]);
        e.local(e.value(n - 1), "2").missing(&[n / 2]);
        // Text inside the recovered object, but not the error itself.
        let id = e.value(n / 2).start - 5;
        e.local(id - 1..id, "").error_count(1);
    }
}
#[test]
fn several_errors() {
    for n in SIZES {
        let ids = [n / 100, n / 4, 3 * n / 4];
        let mut e = Editor::open(&json(n));
        for id in ids {
            e = e.local(e.value(id), "");
        }
        e.missing(&ids);
        e = e.local(e.value(n - 1), "2");
        e.missing(&ids);
        e = e.local(e.value(ids[1]), "5");
        e.missing(&[ids[0], ids[2]]);
        e = e.local(e.value(ids[2]), "6");
        e = e.local(e.value(ids[0]), "7");
        e.missing(&[]);
    }
}
#[test]
fn moved_positions() {
    for n in SIZES {
        let e = Editor::open(&json(n));
        let mut e = e.local(e.value(n / 2), "");
        for _ in 0..3 {
            e = e.local(1..1, r#"{"id":-1,"v":1},"#);
            e.missing(&[n / 2]);
        }
        e = e.local(1..17, "");
        e.missing(&[n / 2]);
        let end = e.text.len() - 1;
        e = e.local(end..end, r#",{"id":-2,"v":1}"#);
        e.missing(&[n / 2]);
    }
}
/// Making or repairing these can change how everything after them is read, so
/// only the result is checked.
#[test]
fn unsafe_boundaries() {
    for n in SIZES {
        let e = Editor::open(&json(n));
        let v = e.value(n / 2);
        let end = e.text.len();
        for (range, insert) in [
            (v.start - 2..v.start - 1, ""),   // a closing quote
            (v.start - 4..v.start - 3, ""),   // an opening quote
            (v.clone(), "[1"),                // an array left open
            (v.end..v.end + 1, ""),           // a closing brace
            (end - 1..end, ""),               // the closing bracket
            (v.start - 2..v.start - 2, r"\"), // an escape
            (v.end + 1..v.end + 2, ""),       // the comma between two objects
            (v.end + 1..v.end + 2, ",,"),     // an empty item
        ] {
            let broken = e.edit(range.clone(), insert);
            assert!(broken.doc.error().is_some());
            let far = broken.edit(7..8, "7");
            let end = range.start + insert.len();
            let back: std::string::String =
                std::string::String::from_utf16(&e.text[range.clone()]).unwrap();
            let fixed = far.edit(range.start..end, &back);
            assert_eq!(fixed.doc.error(), None);
        }
    }
}

/// A long insertion must not turn into one region because of a single error in it.
#[test]
fn pasted_error() {
    let n = 1_000;
    let e = Editor::open(r#"[{"id":-1,"v":1}]"#);
    let paste = json(n).replacen(r#""id":500,"v":1"#, r#""id":500,"v":"#, 1);
    let e = e.edit(1..1, &format!("{},", &paste[1..paste.len() - 1]));
    e.missing(&[500]);
    let e = e.local(e.value(n - 1), "2");
    e.local(e.value(0), "2").missing(&[500]);
}
/// Errors next to each other, or around one another. The rest stays local.
#[test]
fn neighboring_errors() {
    for (broken, count, repaired) in [
        (r#",,{"id":500,"v":},x y"#, 6, 5),
        (r#"{"id":500,"v":} 5"#, 2, 1),
    ] {
        let text = json(1_000).replacen(r#"{"id":500,"v":1}"#, broken, 1);
        let e = Editor::open(&text);
        e.error_count(count);
        for id in [999, 0, 499, 501] {
            e.local(e.value(id), "2").error_count(count);
        }
        e.local(e.value(500), "2").error_count(repaired);
    }
}
/// The list these errors are in still ends where it did.
#[test]
fn errors_around_strings() {
    for n in SIZES {
        for broken in [
            r#"{"id":-1 "v":1}"#,       // a missing comma
            r#"["a" "b"]"#,             // the same between strings
            r#"{"id":-1,"v" 1}"#,       // a missing colon
            r#"{"id":-1,"v":"}"#,       // an unclosed quote
            r#"{"id":-1,v":1}"#,        // an unopened one
            "{\"id\":-1,\"v\":\"\t\"}", // a raw tab
        ] {
            let e = Editor::open(&json(n).replacen(r#"{"id":50,"v":1}"#, broken, 1));
            assert!(e.doc.error().is_some());
            for id in [n - 1, 0] {
                e.local(e.value(id), "2").local(1..1, "0,");
            }
        }
    }
}
/// Deleting a comma or a colon damages one record, and so does typing there.
#[test]
fn deleted_separators() {
    let record = r#"{"id":50,"s":"a","t":true,"l":[1],"o":{"p":1},"v":1}"#;
    for n in SIZES {
        let e = Editor::open(&json(n).replacen(r#"{"id":50,"v":1}"#, record, 1));
        let start = e.value(50).start + 2 - record.len();
        for (i, c) in record
            .char_indices()
            .filter(|(_, c)| matches!(c, ',' | ':'))
        {
            let at = start + i;
            let broken = e.local(at..at + 1, "");
            broken.error_count(1);
            for letter in ["x", "7", "\n"] {
                broken.local(at..at, letter).local(at..at + 1, "");
            }
            broken.local(broken.value(n - 1), "2");
            broken.local(at..at, &c.to_string()).error_count(0);
        }
    }
}
/// One missing or extra bracket damages its own record. The others are read as
/// before, whatever the list is in.
#[test]
fn one_wrong_bracket() {
    let record = r#"{"id":50,"l":["a","b"],"o":{"p":1},"v":1}"#;
    for n in SIZES {
        let list = json(n).replacen(r#"{"id":50,"v":1}"#, record, 1);
        for (from, to) in [
            (r#"{"id":50"#, r#""id":50"#),
            (r#"["a""#, r#""a""#),
            (r#"{"p""#, r#""p""#),
            (r#""b"],"#, r#""b","#),
            (r#""p":1},"#, r#""p":1,"#),
            (r#""v":1},{"id":51"#, r#""v":1,{"id":51"#),
            (r#""b"],"#, r#""b"]],"#),
            (r#""b"],"#, &format!(r#""b"]]{:5000},"#, "")),
            (r#"{"id":51"#, r#"},{"id":51"#),
        ] {
            let list = list.replacen(from, to, 1);
            for text in [
                list.clone(),
                format!("[{list}]"),
                format!(r#"{{"data":{list}}}"#),
                format!(r#"{{"data":{list},"next":1}}"#),
            ] {
                let e = Editor::open(&text);
                let errors = e.doc.diagnostics();
                assert!(errors.len() < 16, "{} in {text:.60}", errors.len());
                assert!(errors.iter().all(|d| d.range.len() < 10), "{errors:?}");
                for id in [0, n - 1] {
                    e.local(e.value(id), "2");
                }
                // An error after the bracket is still found.
                e.local(e.value(n - 1), "").error_count(errors.len() + 1);
            }
        }
    }
}
/// One wrong bracket costs a few errors, whatever groups the list is in. The
/// records after it keep their syntax.
#[test]
fn wrong_brackets_in_nested_lists() {
    for n in SIZES {
        let nested = format!(r#"{{"r":{{"data":{}}}}}"#, json(n));
        for text in [
            nested.replacen(r#"{"id":5,"#, r#""id":5,"#, 1),
            nested.replacen(r#"},{"id":6,"#, r#"}},{"id":6,"#, 1),
            nested.replacen(r#""v":1},{"id":6,"#, r#""v":]1},{"id":6,"#, 1),
            nested.replacen("[", "", 1),
            nested.replacen("[", "1,2],", 1),
        ] {
            let e = Editor::open(&text);
            let errors = e.doc.diagnostics().len();
            assert!(errors < 20);
            for id in [0, n / 2, n - 1] {
                e.local(e.value(id), "2").error_count(errors);
            }
        }
    }
}
/// Every bracket of a record: take it out, type in its place, and put it back.
#[test]
fn editing_brackets() {
    let record = r#"{"id":50,"l":["a","b"],"o":{"p":1},"v":1}"#;
    for n in SIZES {
        let list = json(n).replacen(r#"{"id":50,"v":1}"#, record, 1);
        for text in [
            list.clone(),
            format!(r#"{{"r":{{"data":{list}}}}}"#),
            format!(r#"[{list},{{"d":{list}}}]"#),
        ] {
            let e = Editor::open(&text);
            let start = text.find(record).unwrap();
            for (i, c) in record.char_indices() {
                if !matches!(c, '{' | '}' | '[' | ']') {
                    continue;
                }
                let at = start + i;
                let broken = e.within(MAX_AT_BRACKET, at..at + 1, "");
                assert!((1..16).contains(&broken.doc.diagnostics().len()));
                broken.local(at..at, "x").local(at..at + 1, "");
                broken.local(broken.value(n - 1), "2");
                let fixed = broken.within(MAX_AT_BRACKET, at..at, &c.to_string());
                fixed.error_count(0);
            }
            // Typing one before a value, and taking it back.
            let at = e.value(50).start;
            for bracket in ["[", "]", "{", "}"] {
                e.within(MAX_AT_BRACKET, at..at, bracket)
                    .local(at + 1..at + 1, "7")
                    .local(at + 1..at + 2, "")
                    .within(MAX_AT_BRACKET, at..at + 1, "")
                    .error_count(0);
            }
        }
    }
}
/// The outermost brackets, and the text on either side of them.
#[test]
fn edits_around_the_outermost_value() {
    for n in SIZES {
        let list = json(n);
        for text in [
            list.clone(),
            format!("{list}\n"),
            format!(r#"{{"r":{{"data":{list}}}}}"#),
            format!("{{\n  \"data\": {list},\n  \"next\": 1\n}}\n"),
        ] {
            let e = Editor::open(&text);
            let end = text.trim_end().len();
            let last = &text[end - 1..end];
            e.local(end - 1..end, "")
                .local(end - 1..end - 1, last)
                .error_count(0);
            e.local(0..0, " ").local(0..1, "").error_count(0);
            let mut after = e.clone();
            for (i, c) in r#",{"a":[1]} x"#.chars().enumerate() {
                after = after.local(end + i..end + i, &c.to_string());
            }
            after.local(after.value(n - 1), "2");
            after.local(end..end + 12, "").error_count(0);
        }
        // The members can't stay as they are, but the records in them can.
        for text in [
            format!(r#"{{"data":{list},"next":1}}"#),
            format!(r#"{{"a":1,"data":{list},"next":1}}"#),
            format!(r#"{{"a":1,"r":{{"b":2,"data":{list}}},"more":{list}}}"#),
            format!(r#"{{"a":1,"data":{list}x,"next":1}}"#),
        ] {
            let e = Editor::open(&text);
            let errors = e.doc.diagnostics().len();
            e.local(0..1, "").local(0..0, "{").error_count(errors);
            for (at, c) in [(0, "\""), (1, "}")] {
                e.local(at..at, c).local(at..at + 1, "").error_count(errors);
            }
        }
    }
}
/// Nothing in a long string can be left out, so it has to be parsed.
#[test]
fn a_quote_among_long_items() {
    let long = "a".repeat(600);
    for item in [
        format!(r#""{long}""#),
        format!(r#"{{"t":"{long}","v":1}}"#),
        format!(r#"{{"t":"{long}","tags":["a","b"],"s":"{long}"}}"#),
    ] {
        for n in [250, 2_500] {
            let e = Editor::open(&format!("[{}]", vec![item.as_str(); n].join(",")));
            // The closing quote of the first long string, and of one further on.
            let quote = item.find(&long).unwrap() + long.len() + 1;
            for at in [quote, quote + (n / 2) * (item.len() + 1)] {
                let open = e.edit(at..at + 1, "");
                let closed = open.edit(at..at, "\"");
                closed.error_count(0);
                for e in [open, closed] {
                    let work = e.doc.work();
                    assert!(work.submitted <= 12 * item.len(), "{n} {work:?}");
                }
            }
        }
    }
}
/// Items without errors can move, even if there is an error in their list.
#[test]
fn an_error_among_items_that_move() {
    for n in SIZES {
        let list = json(n);
        let broken = list.replace(&format!(r#""id":{},"#, n / 2), r#""id":?,"#);
        let bracket = |text: &str| text.find(r#"{"id":5,"#).unwrap();
        for (text, at, errors) in [
            (
                format!(r#"[{{"g":1,"items":{list}}},{{"g":2,"items":[]}}]"#),
                None,
                0,
            ),
            (format!(r#"[1,{{"q":1,"a":{list}}},2]"#), None, 0),
            (format!(r#"{{"a":1,"data":{broken},"next":1}}"#), Some(0), 1),
            (format!(r#"{{"r":{{"a":1,"data":{broken}}}}}"#), Some(0), 1),
        ] {
            let e = Editor::open(&text);
            let at = at.unwrap_or(bracket(&text));
            for (old, new) in [(at..at + 1, ""), (at + 1..at + 1, "}")] {
                let wrong = e.edit(old.clone(), new);
                let end = old.start + new.len();
                let repaired = wrong.edit(old.start..end, &text[old]);
                repaired.error_count(errors);
                for e in [wrong, repaired] {
                    let work = e.doc.work();
                    assert!(work.submitted <= 4 * MAX_SUBMITTED, "{text:.60} {work:?}");
                }
            }
        }
        // Each list is shorter than what one attempt may parse.
        let lists: Vec<_> = (0..20).map(|i| format!(r#""k{i}":{list}"#)).collect();
        let e = Editor::open(&format!("{{{}}}", lists.join(",")));
        for e in [e.edit(0..1, ""), e.edit(0..1, "").edit(0..0, "{")] {
            assert!(e.doc.work().submitted <= 32 * MAX_SUBMITTED);
        }
    }
}
/// The items after a list's end, or without its `[`, are still read as items.
#[test]
fn a_list_that_loses_its_bracket() {
    for n in SIZES {
        let numbers = format!("[0, 1{}]", ", 2".repeat(n));
        let records = json(n).replace(',', ", ");
        for text in [numbers, records] {
            let e = Editor::open(&text);
            let comma = text.find(", ").unwrap() + 1;
            for (old, new) in [(0..1, ""), (comma..comma, "]"), (comma + 1..comma + 1, "]")] {
                let broken = e.edit(old.clone(), new);
                let end = old.start + new.len();
                let repaired = broken.edit(old.start..end, &text[old]);
                repaired.error_count(0);
                for e in [broken, repaired] {
                    assert!(e.doc.work().submitted <= MAX_SUBMITTED);
                }
            }
        }
    }
}
/// No single wrong character makes the text around it lose its syntax.
#[test]
fn one_mistake_covers_little() {
    let record = r#"{"id":5,"l":["a",{"k":[1,2]}],"o":{"p":{"q":1}},"v":true}"#;
    let list = [record; 8].join(",");
    for text in [
        format!("[{list}]"),
        format!(r#"{{"r":{{"data":[{list}],"n":2}},"next":1}}"#),
        format!(r#"{{"a":{record},"b":{record},"c":{record}}}"#),
        format!("[[{list}],[{list}]]"),
    ] {
        let text = u(&text);
        for i in 0..text.len() {
            let mut wrong = vec![[&text[..i], &text[i + 1..]].concat()];
            for c in u("{}[]\",:x") {
                wrong.push([&text[..i], &[c], &text[i..]].concat());
            }
            for text in wrong {
                let d = Document::new(Json, &text);
                let widest = d.diagnostics().iter().map(|d| d.range.len()).max();
                let text = std::string::String::from_utf16(&text).unwrap();
                assert!(widest.unwrap_or(0) < 12, "{widest:?} in {text}");
            }
        }
    }
}
/// Most text is unfinished while someone types at its end.
#[test]
fn typing_at_the_end() {
    for n in SIZES {
        let list = json(n);
        for open in ["", r#"{"r":{"data":"#] {
            let mut e = Editor::open(&format!("{open}{}", &list[..list.len() - 1]));
            for c in r#",{"id":-1,"s":"a, b","l":[1,{"p":[]}],"v":1},"#.chars() {
                let end = e.text.len();
                e = e.local(end..end, &c.to_string());
            }
            for _ in 0..20 {
                let end = e.text.len();
                e = e.local(end - 1..end, "");
            }
        }
    }
}
/// The last record of a list is often unfinished. The list still ends there.
#[test]
fn unfinished_last_record() {
    for n in SIZES {
        let list = json(n).replacen("}]", "]", 1);
        for text in [list.clone(), format!(r#"{{"data":{list}}}"#)] {
            let e = Editor::open(&text);
            e.error_count(1);
            e.local(e.value(0), "2").error_count(1);
        }
    }
}
/// The outermost group goes on if a comma and another item follow its bracket.
/// Other text after it is read as a list of its own.
#[test]
fn text_after_the_outermost_value() {
    for (text, objects, count) in [
        (r#"[{"a":1}] {"b":2}"#, 1, 1),
        ("[{}]\n[{}]\n", 1, 1),
        ("[{}]\n, {}]", 2, 1),
        ("[{}] ] ", 1, 1),
        ("[{}]}", 1, 1),
        ("[{}]}\n}", 1, 2),
        ("[{}]}, {}]", 2, 2),
        ("[],", 0, 2),
        ("[{}] x, [{}]", 1, 2),
        (r#"{"a":1}{"a":2}{"a":3}"#, 0, 2),
    ] {
        let e = Editor::open(text);
        assert_eq!(e.objects().len(), objects, "{text}");
        e.error_count(count);
        // Adding and removing what follows the bracket changes how it is read.
        for at in 0..=e.text.len() {
            for piece in PIECES {
                let next = e.edit(at..at, piece);
                next.edit(at..at + u(piece).len(), "");
            }
        }
    }
}
/// A missing comma or colon beside a large list.
#[test]
fn errors_beside_a_list() {
    for n in SIZES {
        let list = json(n);
        for text in [
            format!(r#"{{"n":1 "items":{list}}}"#),
            format!(r#"{{"items":{list} "n":1}}"#),
            format!(r#"{{"items" {list}}}"#),
        ] {
            let e = Editor::open(&text);
            e.error_count(1);
            for id in [0, n / 2, n - 1] {
                let next = e.edit(e.value(id), "2");
                assert!(next.doc.work().submitted <= MAX_SUBMITTED);
                next.error_count(1);
            }
        }
    }
}
/// Nothing encloses these errors.
#[test]
fn errors_at_the_top_level() {
    for n in SIZES {
        let list = json(n);
        for (text, errors) in [(format!("{list} x"), 2), (list[..list.len() - 1].into(), 1)] {
            let e = Editor::open(&text);
            e.error_count(errors);
            for id in [0, n - 2] {
                let next = e.edit(e.value(id), "2");
                assert!(next.doc.work().submitted <= MAX_SUBMITTED);
            }
        }
    }
    // The new digit joins the one after it.
    Editor::open("01").edit(0..1, "5").error_count(0);
}
/// A string is open until its last quote is typed. Here it goes on to the next
/// quote, because no line break comes first.
#[test]
fn typing_a_string() {
    for n in SIZES {
        let mut e = Editor::open(&format!(r#"{{"a":{{"b":{{"c":{}}}}}}}"#, json(n)));
        let mut at = e.value(n / 2).start;
        e = e.edit(at..at + 1, "");
        for c in [r#"""#, "h", "e", "y"] {
            e = e.within(MAX_AT_BRACKET, at..at, c);
            at += 1;
        }
        e.within(MAX_AT_BRACKET, at..at, r#"""#).error_count(0);
    }
}
/// Attempts that fail cost little next to the full parse after them.
#[test]
fn failures_add_up() {
    for n in SIZES {
        let long = "x".repeat(20 * n);
        for (text, at) in [
            // A quote that nothing closes, before a list and beside a long string.
            (format!("[1,{}2]", "3,".repeat(10 * n)), 1),
            (format!(r#"["{long}",1,2,3,4,5,6,7,8,9]"#), 0),
        ] {
            let e = Editor::open(&text);
            let next = if at == 0 {
                e.edit(0..1, "")
            } else {
                e.edit(at..at, "\"")
            };
            assert_eq!(next.doc.work().mode, Mode::Full);
            let size = next.text.len();
            assert!(next.doc.work().submitted <= size + (size / 16).max(512));
        }
        // A paste that ends in an open object, and is most of the new text.
        let e = Editor::open(&format!("[{}2]", "3,".repeat(n)));
        let next = e.edit(1..1, &format!(r#"{{"a":"{long}{long}","#));
        assert_eq!(next.doc.work().submitted, next.text.len());
    }
}
/// An error at every level of a nested item.
#[test]
fn nested_errors() {
    let mut item = format!(r#""{}""#, "x".repeat(1_000));
    for _ in 0..16 {
        item = format!("[{item} 5]");
    }
    for n in SIZES {
        let e = Editor::open(&format!("[{item},{}0]", "1,".repeat(n)));
        e.error_count(16);
        let end = e.text.len() - 1;
        e.local(end - 1..end, "2").error_count(16);
    }
}
/// Only the first 128 errors are listed. Repairing one brings the next into view.
#[test]
fn more_errors_than_are_listed() {
    for errors in [127, 128, 129, 300] {
        let text = json(400).replacen(r#""v":1"#, r#""v":"#, errors);
        let mut e = Editor::open(&text);
        let mut broken: BTreeSet<_> = (0..errors).collect();
        let listed =
            |broken: &BTreeSet<usize>| broken.iter().copied().take(128).collect::<Vec<_>>();
        e.missing(&listed(&broken));
        for id in [399, 0, 60, 126, 127, errors - 1, 1] {
            e = e.local(e.value(id), "2");
            broken.remove(&id);
            e.missing(&listed(&broken));
        }
        // Then cross the limit the other way.
        for id in [0, 60, 1].into_iter().chain((380..400).rev()) {
            e = e.local(e.value(id), "");
            broken.insert(id);
            e.missing(&listed(&broken));
        }
        for id in [0, 395, 2] {
            e = e.local(e.value(id), "4");
            broken.remove(&id);
            e.missing(&listed(&broken));
        }
    }
}

/// Short cases a fuzzer found, where an error next to an edit was lost.
#[test]
fn errors_next_to_edits() {
    Editor::open("[1 2,3 4,5]")
        .edit(1..2, r#""b":0"#)
        .edit(12..12, "5");
    Editor::open(r#"[{"id":1,"v":} 5,1,{"k":[1,2,]} 6,3]"#)
        .edit(12..14, "[]")
        .edit(16..18, "")
        .edit(32..33, ",");
}

/// One edit can also take the list past its limit.
#[test]
fn an_edit_that_fills_the_list() {
    let e = Editor::open(&json(400).replacen(r#""v":1"#, r#""v":"#, 127));
    let e = e.edit(e.value(399), "[,,]");
    e.error_count(128);
    e.edit(e.value(0), "1").error_count(128);
}

const PIECES: [&str; 18] = [
    "", "0", " ", "\n", "[]", "{}", "1,2", "true", r#""b":0"#, ",", "{", "}", ":", "\"", "\\",
    "🦀", "[", "]",
];
#[test]
fn every_small_edit_of_broken_documents() {
    for s in [
        r#"[{"a":},{"b":1},{"c":}]"#,
        r#"{"a":,"b":[1,,2],"c":tru}"#,
        "[1 2, 3 4,5]",
        r#"[{"a":1,"b},2,{"c":3}]"#,
        "[[1,],[2],[,3]]",
        r#"{"x":"y,"z":1,"w":[}"#,
        "[,,,]",
        r#"[1,"a\",2],3"#,
        "[{},{:1},{\"k\" 2}]\n",
        "[\"a\n\",1,\"b\",,2]",
        r#"[{"a":1},"b":2},[3]],4]"#,
        r#"{"a":"b":[1},"c":2],3}, "d":{}} x"#,
    ] {
        let e = Editor::open(s);
        for i in 0..=e.text.len() {
            for j in i..=e.text.len().min(i + 5) {
                for piece in PIECES {
                    let next = e.edit(i..j, piece);
                    // Then one more edit on top of some of them.
                    if (i + j) % 5 == 0 {
                        for k in (0..=next.text.len()).step_by(3) {
                            next.edit(k..(k + 1).min(next.text.len()), "");
                            next.edit(k..k, ",");
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn random_streams_of_broken_documents() {
    let mut seed = 99u32;
    let mut rand = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 7) as usize % n
    };
    let mut local = 0;
    for round in 0..200 {
        let items: Vec<_> = (0..1 + rand(14))
            .map(|i| format!(r#"{{"id":{i},"v":[1,{{"k":"t"}}]}}"#))
            .collect();
        let separator = if round % 2 == 0 { "," } else { ",\r\n" };
        let mut e = Editor::open(&format!("[{}]", items.join(separator)));
        for _ in 0..40 {
            let a = rand(e.text.len() + 1);
            let b = (a + rand(4)).min(e.text.len());
            let broken = e.doc.error().is_some();
            e = e.edit(a..b, PIECES[rand(PIECES.len())]);
            local += usize::from(broken && e.doc.work().mode != Mode::Full);
        }
    }
    assert!(
        local > 100,
        "only {local} edits of broken documents were local"
    );
}
/// Errors come and go around the limit of the list, close together or far apart.
#[test]
fn random_streams_around_the_limit() {
    let mut seed = 7u32;
    let mut rand = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as usize % n
    };
    let (mut local, mut crossed) = (0, 0);
    for _ in 0..150 {
        let item = ["", r#"{"v":}"#, "x 1", "1 2", r#"{"a" 1,"b":[1,,2]}"#][rand(5)];
        let mut items = vec![item; 30 + rand(120)];
        let middle = rand(items.len());
        items[middle] = [r#""id":9}"#, "1,2]", "}}", r#""o"#, "1"][rand(5)];
        let open = ["[", r#"{"r":{"d":["#][rand(2)];
        let close = ["", "]", "]}}"][rand(3)];
        let mut e = Editor::open(&format!("{open}{}{close}", items.join(",")));
        for _ in 0..20 {
            let a = rand(e.text.len() + 1);
            let b = (a + rand(4)).min(e.text.len());
            let full = e.doc.diagnostics().len() == 128;
            e = e.edit(a..b, PIECES[rand(PIECES.len())]);
            crossed += usize::from(full != (e.doc.diagnostics().len() == 128));
            local += usize::from(full && e.doc.work().mode != Mode::Full);
        }
    }
    assert!(
        local > 500 && crossed > 30,
        "{local} local, {crossed} crossed"
    );
}
/// Records with no commas between them, as in JSON Lines.
#[test]
fn records_without_commas() {
    for n in SIZES {
        let lines = json(n).replace("},{", "}\n{");
        for text in [lines[1..lines.len() - 1].to_string(), lines] {
            let e = Editor::open(&text);
            e.error_count((n - 1).min(128));
            for id in [0, n / 2, n - 1] {
                let at = e.value(id);
                e.local(at.clone(), "2")
                    .local(at.clone(), "")
                    .local(at.start..at.start, "x");
            }
            let mut e = e;
            for c in "\n{\"a\":[1]}".chars() {
                let end = e.text.len();
                e = e.local(end..end, &c.to_string());
            }
        }
    }
}
/// Items that move deeper keep to the limit on depth, also when they move again.
#[test]
fn items_that_move_deeper() {
    for depth in [90, 100, 110] {
        let deep = format!("{}1{}", "[".repeat(depth), "]".repeat(depth));
        let list = format!("[{}]", [&*deep; 5].join(","));
        let mut e = Editor::open(&list);
        for step in [15, 15, 1, 7, 1] {
            e = e.edit(0..0, &"[".repeat(step));
            let end = e.text.len();
            e = e.edit(end..end, &"]".repeat(step));
            // The next edit relies on how deep this one left them.
            let end = e.text.len() - step;
            e = e.edit(end..end, "]").edit(end..end + 1, "");
        }
        e.edit(0..38, "");
    }
}
/// A bracket that splits a member, or a list after a comma, is the mistake.
#[test]
fn brackets_in_the_way() {
    for n in SIZES {
        let fields: Vec<_> = (0..n).map(|i| format!(r#""k{i}":{{"l":[1,2]}}"#)).collect();
        let fields = fields.join(",");
        let numbers = "1,".repeat(n);
        for (text, places) in [
            (
                format!(r#"{{"head":12,{fields}}}"#),
                &[(7, "{[}]"), (8, "}]"), (10, "{["), (11, "}]")][..],
            ),
            (format!(r#"{{"head" : 12 ,{fields}}}"#), &[(7, "{[}]")]),
            (
                format!(r#"{{"a":{{"b":[0,{numbers}2],"c":5}},"e":6}}"#),
                &[(13, "}]")],
            ),
        ] {
            let e = Editor::open(&text);
            for &(at, brackets) in places {
                for bracket in brackets.chars() {
                    let broken = e.local(at..at, &bracket.to_string());
                    broken.error_count(1);
                    broken.local(at..at + 1, "").error_count(0);
                }
            }
        }
    }
}
/// A record on the next line shows that the one before it isn't closed.
#[test]
fn typing_a_record_between_lines() {
    let record = r#"{"id":-1,"s":"a, b","l":[1,{"p":[]}],"v":1}"#;
    for n in SIZES {
        let lines = json(n).replace("},{", "}\n{");
        for text in [lines[1..lines.len() - 1].to_string(), lines] {
            let start = 1 + text.find("\n").unwrap();
            let mut e = Editor::open(&text).edit(start..start, "\n");
            for (at, c) in (start..).zip(record.chars()) {
                e = e.edit(at..at, &c.to_string());
                // Until its `]` is typed, this list takes in the next records.
                let work = e.doc.work();
                assert!(work.submitted <= MAX_AT_BRACKET || matches!(c, '[' | ']'));
            }
            e.error_count(n.min(128));
        }
    }
}
/// The search for items passes over the errors at the start.
#[test]
fn a_full_list_before_many_items() {
    for n in SIZES {
        let e = Editor::open(&format!("[{}{}0]", "?,".repeat(128), "0,".repeat(n)));
        let end = e.text.len();
        e.within(300, end - 2..end - 1, "1");
    }
}
/// While someone types a string before other text, only the string is an error.
#[test]
fn typing_an_open_string() {
    for (before, after) in [
        ("[{\n  \"a\": ", ",\n  \"b\": 1\n}]"),
        ("[{\n  \"a\": ", "\n}, 2]"),
        ("{\"a\":[", "]}"),
        ("[1, ", ", ]\n"),
    ] {
        let mut e = Editor::open(&format!("{before}{after}"));
        let mut at = before.len();
        for c in "\"Hi, you two".chars() {
            e = e.edit(at..at, &c.to_string());
            at += 1;
            if c != ',' && c != ' ' {
                let errors = e.doc.diagnostics();
                assert_eq!(errors[0].range, before.len()..at);
            }
        }
        e.edit(at..at, "\"");
    }
}
