use textify_json::{Document, Json, JsonNode, JsonToken, MAX_DEPTH, Node};
use textify_syntax::nested::{Kind, Mode};
fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
fn doc(s: &str) -> Document {
    Document::new(Json, &u(s))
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
fn verify(d: &Document, s: &[u16]) {
    let f = Document::new(Json, s);
    assert_eq!(d.error(), f.error());
    assert_eq!(d.diagnostics(), f.diagnostics());
    assert_eq!(d.green().source(), s);
    compare(d.green(), f.green());
}
#[test]
fn grammar() {
    for s in [
        r#"{"n":-1.2e+3,"items":[false,true,null,0],"key":"\u2600\t\"\\\/"}"#,
        "[]",
        "{ }",
        "\r\n 0\t",
        "true",
        r#""🦀,[]""#,
    ] {
        let d = doc(s);
        assert_eq!(d.error(), None, "{s:?}");
        assert_eq!(d.green().source(), u(s));
    }
    for s in [
        "",
        " ",
        "0.",
        ".2",
        "-",
        "1e-",
        "01",
        "[0,]",
        "[1 2]",
        "{\"a\":}",
        "{x:5}",
        "false1",
        "{}[]",
        "null\u{b}",
        "\"a\n\"",
        "[",
        "\"\\x21\"",
        "\"\\u3h55\"",
        "/*a*/null",
    ] {
        let d = doc(s);
        assert!(d.error().is_some(), "{s:?}");
        assert_eq!(d.green().source(), u(s));
    }
    let d = Document::new(Json, &[34, 0xd800, 34]);
    assert_eq!(d.green().source(), [34, 0xd800, 34]);
    assert!(d.edit(3..4, &[]).is_none());
    let valid = "[".repeat(MAX_DEPTH) + "0" + &"]".repeat(MAX_DEPTH);
    let d = doc(&valid);
    assert!(d.error().is_none());
    let next = d.edit(MAX_DEPTH..MAX_DEPTH + 1, &u("[]")).unwrap();
    assert!(next.error().is_some());
    assert!(doc(&"[".repeat(5000)).error().is_some());
}
#[test]
fn exhaustive_ranges() {
    for s in [
        r#"{"a":[10,true,{"x":"é\""}],"b":{}}"#,
        "[ 0, 12 , 34, 56 ]",
        "\n { \"x\" : \"y\" }\n",
        "",
        r#"{"a":1,}"#,
    ] {
        let a = u(s);
        let d = doc(s);
        for i in 0..=a.len() {
            for j in i..=a.len() {
                for t in [
                    "", "0", " ", "\n", "[]", "{}", "1,2", "true", "\"b\":0", ",", "{", "}", ":",
                    "\"", "\\", "🦀",
                ] {
                    let v = u(t);
                    let mut s = a.clone();
                    s.splice(i..j, v.iter().copied());
                    let next = d.edit(i..j, &v).unwrap();
                    verify(&next, &s);
                }
            }
        }
    }
}
#[test]
fn seeded_streams() {
    let mut seed = 678u32;
    let mut rand = |n: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed as usize) % n
    };
    let mut choices = [
        "\n", "\r\n", " ", ",", "0", "1", "null", "false", "[]", "{}", ":", "\"x\"", "\\", "\t",
        "[", "]", "{", "}", "\"", "🔥", "",
    ]
    .map(u)
    .to_vec();
    choices.push(vec![0xd800]);
    for _ in 0..100 {
        let mut text = u(r#"{"a":[1,2,{"hello":"🪴"}],"b":false,"c":{}}"#);
        let mut d = Document::new(Json, &text);
        for _ in 0..100 {
            let a = rand(text.len() + 1);
            let b = a + rand((text.len() - a + 1).min(6));
            let ins = &choices[rand(choices.len())];
            let next = d.edit(a..b, ins).unwrap();
            let mut s = text.clone();
            s.splice(a..b, ins.iter().copied());
            verify(&next, &s);
            if next.error().is_none() || rand(8) == 0 {
                d = next;
                text = s
            }
        }
    }
}
#[test]
fn wide_sibling_splices() {
    let mut text = u(&("[".to_owned() + &"{\"id\":1},".repeat(10000) + "{}]"));
    let mut d = Document::new(Json, &text);
    let last = d
        .red()
        .token_at(text.len() - 2)
        .unwrap()
        .parent()
        .unwrap()
        .green()
        .clone();
    for i in 0..400 {
        let at = 1 + (i * 37 % 9999) * 9;
        let insert = u("{\"id\":2},");
        let next = d.edit(at..at, &insert).unwrap();
        assert_eq!(next.work().mode, Mode::Siblings);
        assert!(next.work().submitted <= 24);
        text.splice(at..at, insert);
        if i % 100 == 0 {
            verify(&next, &text)
        }
        d = next;
    }
    verify(&d, &text);
    let end = d.red().token_at(text.len() - 2).unwrap();
    assert!(last.shares(end.parent().unwrap().green()));
}
#[test]
fn identity_ranges_and_recovery() {
    for src in [
        r#"{"a":"One","b":[2]}"#,
        "{\n  \"a\": \"One\",\n  \"b\": [2]\n}",
    ] {
        let d = doc(src);
        let pos = src.find("One").unwrap();
        let target = d.red().token_at(pos).unwrap();
        assert_eq!(target.green().kind(), Kind::Token(JsonToken::String));
        let far = d.red().token_at(src.find('2').unwrap()).unwrap();
        let changed = d.replace(&target, &u("\"Longer\"")).unwrap();
        assert!(changed.replace(&target, &[]).is_none());
        assert_eq!(changed.work().submitted, 8);
        let shifted = changed.red().token_at(far.range().start + 3).unwrap();
        let old = far.parent().unwrap().green();
        assert_eq!(old.kind(), Kind::Node(JsonNode::Array));
        assert!(old.shares(shifted.parent().unwrap().green()));
        let broken = d.edit(pos - 1..pos, &[]).unwrap();
        assert!(broken.error().is_some());
        let back = broken.edit(pos - 1..pos - 1, &[34]).unwrap();
        verify(&back, &u(src));
        let same = d.edit(pos..pos + 3, &u("One")).unwrap();
        assert_eq!(same.work().mode, Mode::Unchanged);
        assert!(same.green().shares(d.green()));
    }
}

#[test]
fn partial_documents() {
    let pad = "x".repeat(64);
    let s = &format!(r#"{{"start":"{pad}","mid":123,"end":{{"x":true}}}}"#);
    let d = doc(s);
    let p = s.find("123").unwrap();
    let tail = d.red().token_at(s.find("true").unwrap()).unwrap();
    let original = tail.parent().unwrap().parent().unwrap().green();
    let broken = d.edit(p..p + 3, &[]).unwrap();
    assert_eq!(broken.diagnostics()[0].kind, JsonToken::MissingValue);
    assert_eq!(broken.diagnostics()[0].range, p..p);
    assert_eq!(broken.work().mode, Mode::Siblings);
    let shifted = broken.red().token_at(tail.range().start - 3).unwrap();
    assert!(original.shares(shifted.parent().unwrap().parent().unwrap().green()));
    let fixed = broken.edit(p..p, &u("123")).unwrap();
    assert_eq!(fixed.work().mode, Mode::Siblings);
    assert_eq!(fixed.error(), None);
    verify(&fixed, &u(s));
    for s in [
        r#"{"a":,"b":true}"#,
        r#"{"a": 1 "b":true}"#,
        r#"{"a": 1, "b":true"#,
        r#"{"a":tru,"b":true}"#,
        r#"{"a":[1,],"b":true}"#,
    ] {
        let d = doc(s);
        assert!(d.error().is_some());
        assert_eq!(
            d.red()
                .token_at(s.find("true").unwrap())
                .unwrap()
                .green()
                .kind(),
            Kind::Token(JsonToken::True)
        );
        assert_eq!(d.green().source(), u(s))
    }
}
#[test]
fn no_diagnostic_cascade() {
    let s = format!(
        "[{}{{\"end\":true}}]",
        r#"{"name":"Topic 1000","ok":true},"#.repeat(500)
    );
    let p = s.find("\"Topic").unwrap();
    let d = doc(&s).edit(p..p + 1, &[]).unwrap();
    assert_eq!(d.diagnostics().len(), 1);
    assert_eq!(
        d.red()
            .token_at(s.rfind("true").unwrap() - 1)
            .unwrap()
            .green()
            .kind(),
        Kind::Token(JsonToken::True)
    );
    assert_eq!(
        doc(&format!("[{}]", ",".repeat(500))).diagnostics().len(),
        128
    );
}
/// The text of each token of a kind, without its quotes.
fn texts(d: &Document, kind: JsonToken) -> Vec<String> {
    let text = d.green().source();
    let mut out = Vec::new();
    d.visit_tokens(0..text.len(), &mut |k, r| {
        if k == kind {
            out.push(String::from_utf16(&text[r.start + 1..r.end - 1]).unwrap())
        }
    });
    out
}
#[test]
fn keys_are_not_strings() {
    // Each edit goes on from the last one.
    let mut d = doc(r#"{"a":"x","b":["y","z"]}"#);
    let mut text = d.green().source();
    let steps: [(&str, &str, &[&str], &[&str]); 10] = [
        ("", "", &["a", "b"], &["x", "y", "z"]),
        // Within one key and one value.
        ("a", "aa", &["aa", "b"], &["x", "y", "z"]),
        ("x", "xx", &["aa", "b"], &["xx", "y", "z"]),
        // A key without its colon or its value is still one.
        (":\"xx\"", "\"xx\"", &["aa", "b"], &["xx", "y", "z"]),
        ("\"xx\"", "", &["aa", "b"], &["y", "z"]),
        // A colon and a comma decide what the next string is.
        ("\"aa\"", "\"aa\":\"c\"", &["aa", "b"], &["c", "y", "z"]),
        (":\"c\"", ",\"c\"", &["aa", "c", "b"], &["y", "z"]),
        // So does the kind of the group.
        ("[\"y\"", "{\"y\"", &["aa", "c", "b", "y", "z"], &[]),
        ("{\"y\"", "[\"y\"", &["aa", "c", "b"], &["y", "z"]),
        ("{\"aa\"", "[\"aa\"", &[], &["aa", "c", "b", "y", "z"]),
    ];
    for (from, to, keys, values) in steps {
        let source = String::from_utf16(&text).unwrap();
        let at = source.find(from).unwrap();
        d = d.edit(at..at + from.len(), &u(to)).unwrap();
        text = u(&source.replacen(from, to, 1));
        verify(&d, &text);
        let source = String::from_utf16(&text).unwrap();
        assert_eq!(texts(&d, JsonToken::Key), keys, "{source}");
        assert_eq!(texts(&d, JsonToken::String), values, "{source}");
    }
}
