# Read hashtags, mentions and their values in Markdown

### D1 — The application lists the names of its extensions when it opens a text

Proposed: awaiting operator approval.

> Leave the mechanism for selecting recognized names open. (#127)

The list is part of the language: `Markdown::with_extensions(&[&["due"], &["schedule", "due date"]])`
in Rust, and `mentionExtensions` in JavaScript. A name is its decoded parts, so `/` and quotes in one
need no rules of their own. It matches exactly, also in upper and lower case.

The parser needs the list. `**lead**` in `@alex(**lead**)` is bold, and in a known extension it isn't,
so this can't be decided after the text is read.

- **The list can't change while a text is open.** An application that changes it opens the text again.
- **The list stays in memory until the program ends**, or in JavaScript until the editor is gone.
  Each line of a document refers to its language, and counting those references would make every edit
  slower. An application has one list, so this is a few bytes.
- **Each line takes 8 bytes more**, or 4 in WebAssembly.

Rejected:

- **A function that the parser calls for each name.** A browser would have to call from WebAssembly into
  JavaScript, and its answer could change without an edit.
- **Always reading the value, and letting the application ignore it.** An unknown name would then hide
  the Markdown in its parentheses.

### D2 — Hashtags and mentions are always read

Proposed: awaiting operator approval.

> Decide whether recognition should be configurable for strict Markdown consumers (#125)

> Decide how applications enable mention recognition and what happens to forms like `[@smith04, p. 7]`. (#126)

There is no option, as for wiki links. It would be a second grammar to test, and nobody needs it yet. An
application that doesn't want them shows the element's text.

`[@smith04, p. 7]` is a link without an address, as any `[text]` is, with a mention in it. An application
that has citations finds both in the tree.

> whether to add Bear's `#multi word/tag#` form separately (#125)

Not here. Quotes and backslashes cover names with spaces.

### D3 — What a name without quotes can hold

Proposed: awaiting operator approval.

- **Letters, digits and combining marks of any script.** White space, punctuation and symbols end it, by
  the same table that decides where emphasis starts. So do characters that nobody sees, such as the
  direction marks that some programs put around a name. D7 adds emoji and periods.
- **`-` and `\ ` only between two of those.**
- **`_` only between two letters or digits.** There it can't be a mark of emphasis. So `_#work_`, `@_a_` and
  `_#a_🎉` keep theirs.
- **A backslash before ASCII punctuation makes it part of the name**, also a comma, but not at the start of a part.
  CommonMark's example 76 has `#\##`, which has to stay text.

The `#` or `@` has to be at the start, or after something that can't be in a word. It is text after `/`, `#`, `@`,
`&` or `=`, and after a `-` or `_` that ends a word, such as in `a_@b.com`. It is also text in an address
with `://`, up to the next white space.

One cost of this is accepted: **`[[#Heading` is a tag until its `]]` is there.** That is only a color while
someone types.

### D4 — Three pairs of quotes

Proposed: awaiting operator approval.

> Check what smart keyboards insert after `#`, `@` and `/` before accepting other quote pairings. (#125)

`"a b"`, `“a b”` and `”a b”` are read. macOS 27 was asked through `NSSpellChecker`, which does this for
text views. After `@` and `/` it gives `“a b”`. After `#` it gives `”a b”`, because it takes the quote for a
closing one. Keyboards on iOS, Android and Windows weren't checked.

A backslash doesn't escape a smart quote. A name that holds one goes in straight quotes.

Text can have a `#` or `@` in quotes of its own, as in `Press "#", then **hold** "*"`. Two rules keep the quote
after the sign from starting a name there:

- **White space can't be right inside the quotes of a name.** So `"a #" or "b"` has no name.
- **After a `"` right before the sign, the next `"` ends that quotation.** So `"#"和"@"` has no name either, and
  `"@a/","@b/"` has the names `a` and `b`.

### D5 — A value is what is written, up to the `)` that fits

Proposed: awaiting operator approval.

- Parentheses in it can nest. One with a backslash doesn't count.
- It is on one line. In a table, a `|` needs a backslash, as anywhere in a cell.
- It counts before links and emphasis, as code does. In `([#a(b](c) *d*)`, the value is `b](c) *d*`. Which of the two
  `(` isn't finished can't be told from the text.
- Nothing in it is Markdown, and its backslashes stay. An application that wants a literal `)` takes them
  out itself.
- `#a()` has a value that is empty. It has both marks, and no `Value` token.
- **Without its `)`, `#a(b` is the tag `#a` and then text.** A known `@due(b` is an `Extension` that ends after
  the `(`, and then text. So its missing last mark says that it isn't finished.

The parentheses of a paragraph are paired once, when the first name needs it. So many that never close don't
each read on to the end.

### D6 — A part of a name is one token, as it is written

Proposed: awaiting operator approval.

`Name` holds the quotes and backslashes, as a `Title` and a `Url` do. `textify_markdown::name` and `nameOf` in
JavaScript take them out. Two names are the same if each of their parts is, so a list of parts is the
identity, and not a joined string.

The marks around the parts are `NameMark`. They aren't `LinkMark`, because an editor usually shows the `#` in
the color of the tag, and the brackets of a link faintly.

### D7 — Emoji, periods and digits alone can be a name without quotes

- **An emoji can be anywhere in a name**, also alone, as in `#🎉`. That is a character that shows as one by
  itself, in Unicode's `Emoji_Presentation`, or a symbol with U+FE0F after it, as in `❤️`. Other symbols still end a
  name, such as `→`, `€` and `™`.
- **A `#` that is part of an emoji starts no name.** The keycap `#️⃣` is a `#` and two marks.
- **A period is in a name if a letter or a digit comes right after it.** So `@john.doe` is whole, and `Ask @john.`
  ends before the period.
- **Digits alone are a hashtag**, as in `#123`, `#2027/01` and `#2027-01-08`. An application can take `#123` for the
  number of an issue. After `@` they are text, also with `/` or `.` between them, because `@2.50` is an
  amount. With a `-`, as in `@2027-01-08`, or in quotes, they are a mention.

Two costs of the period are accepted. `Thanks @john.See you` has a mention of `john.See`, because a space is missing,
which is rare. And `@example.com` is one mention.

A comma without a backslash always ends a name. Between two words it nearly always separates them, as in `@john,@ana`.
