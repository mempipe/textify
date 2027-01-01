# Textify

Textify is a Rust text engine for building editors that keep text and syntax in sync as you type.

> **Early project.** This is a 0.5.0 prototype. The API may change, and no package is published yet. Use it from a checkout.

## How it works

Say your editor shows this Mermaid mindmap as a diagram:

```text
mindmap
  root((Launch))
    Docs
    Demo
```

A user renames the `Docs` node to `Guides`.

1. Your editor, the host, submits a text replacement: `Docs` becomes `Guides`.
2. Textify updates the syntax snapshot and maps the selection. A caret in `Demo` stays in `Demo`, even though the text before it grew.
3. The host redraws the affected view.

The plain text remains the source of truth. The diagram is a view of it.

## What it does

- **Persistent text snapshots:** an edit produces a new snapshot and leaves earlier ones intact.
- **Atomic transactions:** the changes in a transaction apply together or not at all.
- **UTF-16 position mapping:** carets and selections carry across edits, in the units JavaScript strings use.
- **Shared text storage:** the buffer and the syntax can refer to the same text instead of each keeping a copy.
- **Incremental syntax:** syntax updates follow text edits.
- **Native Rust and WebAssembly:** the same engine runs in both.

Your editor handles rendering, input and collaboration. The core has no JavaScript, UI or [Yrs](https://github.com/y-crdt/y-crdt) dependency.

## Set up a clone

You need [rustup](https://rustup.rs) and [proto](https://moonrepo.dev/docs/proto/install).

```bash
git clone https://github.com/mempipe/textify.git
cd textify
rustup toolchain install
proto use
pnpm install --frozen-lockfile
```

`rustup` installs the Rust version and WebAssembly target in `rust-toolchain.toml`. `proto` installs the versions of moon, Node and pnpm in `.prototools`.

Then check formatting, lint, build and test everything:

```bash
moon check --all
```

## Use it from Rust

This is the rename above. It needs `textify-syntax`, `textify-editor` and `textify-mermaid` as path dependencies on your checkout. The [project map](#project-map) shows where they are.

```rust
use textify_editor::{
    Affinity, Change, Origin, Snapshot,
};
use textify_mermaid::Mermaid;
use textify_syntax::Document;

fn main() {
    let text = "mindmap
  root((Launch))
    Docs
    Demo
";
    let source: Vec<u16> =
        text.encode_utf16().collect();
    let before =
        Snapshot::<Document<Mermaid>>::open(
            Mermaid, &source,
        );

    // Docs is at 29..33. The caret is at 38,
    // the start of Demo.
    let guides: Vec<u16> =
        "Guides".encode_utf16().collect();
    let rename = [Change::new(29..33, &guides)];
    let edit =
        before.transaction(Origin::Local, &rename);
    let after = before.apply(edit).unwrap();

    let caret =
        after.mapping.map(38, Affinity::After);
    assert_eq!(caret, Some(40));

    // The old snapshot is unchanged.
    let old = before.buffer().len();
    let new = after.snapshot.buffer().len();
    assert_eq!(new, old + 2);
}
```

For text without syntax, depend on `textify-editor` with `default-features = false` and use `Snapshot::<()>`.

To see a language defined with the public API, run the example:

```bash
cargo run -p textify-syntax --example records
```

The crates support Rust 1.88 and later, except `textify-yrs`, which needs 1.95. Development uses the newer version in `rust-toolchain.toml`.

## Use it from JavaScript

Build the WebAssembly modules:

```bash
moon run textify-wasm:build
```

Save this as `packages/textify-wasm/example.mjs` and run it with `node packages/textify-wasm/example.mjs`:

```js
import {readFile} from 'node:fs/promises'
import {openEditor} from '@mempipe/textify'

const path = import.meta.resolve(
  '@mempipe/textify/editor.wasm')
const module = await WebAssembly.compile(
  await readFile(new URL(path)))

const source = `mindmap
  root((Launch))
    Docs
    Demo
`
const doc = openEditor(module, source, 'mermaid')

const from = source.indexOf('Docs')
const caret = source.indexOf('Demo')
doc.apply([{from, to: from + 4, insert: 'Guides'}])

console.log(doc.slice())
console.log(caret, '->', doc.map(caret)) // 38 -> 40
```

In a browser, compile the module with `WebAssembly.compileStreaming(fetch(url))` instead. The package's entry imports nothing from Node.

Each function takes a compiled module:

- **`openEditor`** edits text as `plain`, `mermaid`, `markdown` or `json`. It uses `editor.wasm`. It can also [say what the text is](#read-the-syntax).
- **`openJson`** edits JSON and inspects its syntax. It uses `json.wasm` or `syntax.wasm`.
- **`openOutline`** does the same for a Mermaid mindmap, Gantt chart, sequence diagram or flowchart. It uses `lines.wasm` or `syntax.wasm`.
- **`openVersions`** is `openEditor` for a host whose own state never changes, such as CodeMirror's. See [Keep older versions](#keep-older-versions).

### Read the syntax

An editor from `openEditor` answers from the tree it already has:

- **`tokens(from, to)`** lists the tokens that overlap a range, in order. Ask for the visible lines to highlight them.
- **`diagnostics(from, to)`** lists the errors in a range.
- **`pathAt(position)`** is the token at a position, then everything around it, such as its task or topic. At the end of the text it is empty.
- **`tree(from, to)`** is the part of the syntax tree that overlaps a range or touches it. Ask for the visible part to draw it, or for all of it for an outline or a chart.
- **`changed()`** lists the ranges to read again after the last edit.

Without a range, `tokens`, `diagnostics` and `tree` cover the whole text. In plain text the first four are `null`, and `changed()` is empty.

```js
const chart = openEditor(module,
  'gantt\n  Plan :a1, 2026-12-01,', 'mermaid')

console.log(chart.pathAt(8).map(e => e.kind))
// [ 'Name', 'Task', 'Document' ]
console.log(chart.diagnostics(6, 29))
// [ { from: 29, to: 29, kind: 'MissingEnd' } ]
```

- **Missing syntax has `from` equal to `to`**, and is found at either end of a range too. An error with text, such as `Unexpected`, covers that text.
- **A token has a `language`** as well as a `kind`. In a Markdown note, a fenced diagram's tokens are `mermaid` and frontmatter's are `yaml`. An `Item` is a topic in Mermaid and a list entry in YAML. The names are in [`kinds.mjs`](packages/textify-wasm/src/kinds.mjs).
- **In a Markdown note, a path goes on** from a topic's parents to its fence and its headings.
- **To change what you read, pass the version you read it from:** `doc.apply(changes, {base: version})`. If the text has changed since, that throws.

`tree()` returns the document. An element such as a line, a group or a link has `children`, and a token doesn't. The tokens are the whole text, in order. In Mermaid and Markdown, a `Branch` is a line, then everything inside it. That line is a topic, a section, a heading, an opening fence, or the start of a block in a sequence diagram or of a subgraph:

```js
const text = 'mindmap\n  Plan\n    Docs\n    Demo\n'
const topics = node => node.children
  .filter(child => child.kind === 'Branch')
  .map(branch => {
    const label = branch.children[0].children
      .find(token => token.kind === 'Label')
    const name = label ? text.slice(label.from, label.to) : ''
    return {name, topics: topics(branch)}
  })

console.log(JSON.stringify(topics(openEditor(module, text, 'mermaid').tree())))
// [{"name":"Plan","topics":[{"name":"Docs","topics":[]},{"name":"Demo","topics":[]}]}]
```

- **Read it again after an edit.** It takes about 0.1 ms for a mindmap of 100 topics, and 1 to 5 ms for 100,000 units. A screen of a long note takes less than 1 ms.
- **Ask once for each visible range, not for each line.** Markdown reads a whole paragraph for any part of it, in `tree` and in `tokens`, because a mark can pair with one many lines away. In Rust on an Apple M4 Pro, the tree of 12 lines in a 500-line paragraph takes 0.08 ms in one call, and 0.9 ms in 12. To draw one line from the tree, keep what overlaps it or touches it. That is the same as asking for the tree of the line alone.
- **A fence is one branch**, up to its closing line. A diagram inside it has the same branches as in a file of its own.
- **Frontmatter has no branches.** Its lines are all directly under the document, or under the fence of its diagram.
- **At the end of the text, an error for what a diagram never closes isn't in the tree**, such as a quoted label without its last quote. `diagnostics()` has it.

An application that keeps tokens for the whole text, such as a list of errors, can update only what an edit changed:

1. Move what you kept: `doc.map(from, 'after')` and `doc.map(to, 'before')`. Move missing syntax with `'after'`. Drop a token that has no text left.
2. Drop what overlaps a range in `doc.changed()`, and missing syntax at either end of one.
3. Call `doc.tokens(from, to)` for each of those ranges.

You then have the tokens of the new text. After `openEditor`, the one range is the whole text.

- **Do this after every `apply`, before the next one.** `map` only describes the last call. After `apply([])` nothing moves, so there is nothing to do, though `changed()` still lists the ranges of the last edit.
- **Keep only what you show, such as names and not spaces.** Moving a token costs about as much as reading one. If you keep every token and do little with each, reading them all again can be as fast. For 100,000 units of Mermaid or Markdown, both take 1 to 2 ms.
- **A range can hold tokens that stayed the same.** It covers whatever was parsed again, such as a line.
- **An edit can change syntax far away.** Without its first `[`, a JSON list also has a wrong `]` at its end. The two ranges are separate.
- **What encloses an element can change without a range for it.** When you indent a mindmap topic or change a heading's level, what is below it can get another parent. Read `tree()` again if you need the nesting.
- **JSON's list of errors stops at 128.** Look for errors among the tokens instead if you keep all of them.

In Rust, `textify-session` has the same queries, and `apply_to` takes the version.

[`examples/codemirror`](examples/codemirror) highlights Mermaid and JSON in CodeMirror this way. It colors Markdown by reading `tree` for the visible lines after each edit, and also has the [editor with Live Preview](#edit-markdown-with-live-preview). To open it, run:

```bash
moon run codemirror:start
```

### Markdown

Textify reads [CommonMark 0.31.2](https://spec.commonmark.org/0.31.2/), and tables, task lists and strikethrough as [GFM](https://github.github.com/gfm/) does. It reads [wiki links](#wiki-links) as Obsidian does, and [footnotes](#footnotes) as GitHub does. It also reads [hashtags and mentions](#hashtags-and-mentions). The tree has an element for each of these:

- **Blocks:** `Heading`, `SetextHeading`, `Paragraph`, `Quote`, `List`, `OrderedList`, `Item`, `Table`, `HtmlBlock`, `Rule`, `Definition` and `Footnote`. A fence is a `Branch`. Each line of indented code is an `Indented`.
- **Inside a line:** `Strong`, `Emphasis`, `Strikethrough`, `CodeSpan`, `Link`, `Image`, `Autolink`, `WikiLink`, `Embed`, `FootnoteReference`, `Hashtag`, `Mention` and `Extension`.
- **Marks and other parts are tokens**, such as `EmphasisMark`, `Url`, `TaskMark` and `HardBreak`.

```js
const note = openEditor(module, '> - a **b\n>   c** [d]\n', 'markdown')
console.log(note.pathAt(6).map(e => e.kind).join(' < '))
// EmphasisMark < Strong < Paragraph < Item < List < Quote < Document
```

An element holds all of its text, with its marks and its line break. So a paragraph in a quote also holds the `>` of its later lines. A token never does, so a `Title`, a `Label` or an `Html` that such a mark or some indentation cuts is several tokens. Put their texts together to get the whole.

These differ from CommonMark:

- **`[text]` is always a link**, whether or not the note defines it. Look for the `Definition` with the same `Label` in the tree to find its address. This also makes a link of `a[0]`. Inside a link with an address it is text, so `[see a[0]](address)` is one link.
- **`[[Page]]` is a wiki link, `[^1]` is a footnote's, and `#work` and `@ana` are a hashtag and a mention.** The next sections say more.
- **At most 64 quotes, list items and footnotes can be open at once.** Deeper marks are text.
- **A tab belongs to one element.** When it is partly the space after an item's mark, all of it goes there.
- **`&name;` is an `Entity` with any name.** Textify has no list of the names that exist.
- **A first line of `---` opens frontmatter**, if a later line of `---` closes it.
- **`---` or `===` right below a definition that is longer than a line** becomes part of the definition. What follows is then in a `Branch`, as if below a heading. Put a blank line between them to avoid it.
- **Only `\n` ends a line**, also after a `\r`. A `\r` alone doesn't.

[`tests/commonmark.rs`](crates/languages/textify-markdown/tests/commonmark.rs) checks every official example, and lists the 10 of 652 that are read differently.

#### Wiki links

`[[Page#Heading|Alias]]` is a `WikiLink`, and `![[Page]]` is an `Embed`. Textify reads them as Obsidian does. This shows the parts of one:

```js
const links = openEditor(module, '[[Page#Heading|Alias]]', 'markdown')
const [paragraph] = links.tree().children
console.log(paragraph.children[0].children.map(e => `${e.kind} ${links.slice(e.from, e.to)}`))
// ['LinkMark [[', 'Target Page', 'LinkMark #', 'Fragment Heading', 'LinkMark |', 'Text Alias', 'LinkMark ]]']
```

- **A part that is empty has no token.** `[[#Heading]]` has no `Target`, and `[[Page]]` has only a `Target`. `[[]]` isn't a wiki link.
- **The parts are plain text.** A `Fragment` is all that follows the first `#`, such as `One#Two` or `^block`. A part keeps the spaces around it, which Obsidian ignores in a page's name.
- **In a table, write `[[Page\|Alias]]`.** The `\|` is one mark.
- **A wiki link wins over an address after it.** So `[[Page]](address)` is a wiki link and then text. GitHub reads that as a link to `address`, and package READMEs sometimes use it.
- **It also wins over emphasis**, as any link does in CommonMark. In `*[[a*b]]*` Obsidian lets the emphasis end inside the link.

Textify doesn't look for the page. Your application does that, and decides what an embed shows.

#### Footnotes

`[^1]` is a `FootnoteReference`, and `[^1]: text` starts a `Footnote`. Each has a `Label`:

```js
const notes = openEditor(module, 'Text[^1].\n\n[^1]: The note.\n\n    More of it.\n', 'markdown')
const footnote = notes.tree().children.find(e => e.kind === 'Footnote')
console.log(notes.slice(footnote.children[1].from, footnote.children[1].to)) // 1
console.log(footnote.children.filter(e => e.kind === 'Paragraph').length) // 2
```

- **A footnote holds blocks, as a list item does.** Indent them by four spaces. Text right below its paragraph needs no indentation.
- **`[^1]` is always a reference**, whether or not the note has a footnote with that label. Look for the `Footnote` in the tree to find out. Upper and lower case are the same on GitHub.
- **`[^1](address)` is a link.** So is a label with a space in it, such as `[^a b]`, as any `[text]` is.
- **A blank line with spaces in it, or in a quote, doesn't end a footnote.** On GitHub it does, and what is indented below it becomes code.

Textify doesn't number footnotes, and doesn't read `^[a note in the text]`.

#### Hashtags and mentions

`#work/design` is a `Hashtag`, and `@org/design` is a `Mention`. Each part of the name is a `Name`. `nameOf` gives what a part says:

```js
import {nameOf} from '@mempipe/textify'

const tagged = openEditor(module, 'Plan #work/"Product Design"(3).', 'markdown')
const tag = tagged.tree().children[0].children.find(e => e.kind === 'Hashtag')
const read = kind => tag.children.filter(e => e.kind === kind).map(e => tagged.slice(e.from, e.to))
console.log(read('Name').map(nameOf), read('Value'))
// [ 'work', 'Product Design' ] [ '3' ]
```

Compare names part by part. `#"AC/DC"` has one part, and `#AC/DC` has two. In Rust, `textify_markdown::name` does what `nameOf` does.

**A name without quotes** holds letters, digits and combining marks of any script, and emoji. `#🎉` and `#party🎉` are hashtags.

- **`-` is part of it only between two of those**, and `_` only between two letters, digits or marks. So `_#work_` is emphasis around a tag.
- **A period is part of it only right before a letter or a digit.** `@john.doe` and `#v1.2` are whole, and the period after `Ask @john.` isn't in the name. Without a space after a sentence, as in `@john.See`, it is.
- **Anything else ends it**, such as a space, a comma or a `+`.
- **A backslash adds a space or ASCII punctuation**, after the first character of a part. `#Product\ Design` and `#AC\/DC` each have one part.
- **Digits alone are a hashtag, but not a mention.** `#123` and `#2027-01-08` are hashtags, and `@2` and `@2.50` are text. With a `-`, as in `@2027-01-08`, they are a mention. Your application decides whether `#123` is a tag or the number of an issue.

**In quotes**, a part can hold anything on its line, with `\"` for a quote and `\\` for a backslash. The quotes are `"…"` or `“…”`. `”…”` works too, because that is what smart quotes on a Mac make after `#`. With white space right inside the quotes, or a letter or a digit right after them, the part isn't read.

**The `#` or `@` comes at the start of a line, or after a space or punctuation.** That also holds for scripts without spaces, so `你好#标签` has no hashtag. These stay text:

| Text | Why |
| --- | --- |
| `C#`, `a@b.com`, `url#frag`, `a_@b.com` | It is in a word. |
| `docs/#a`, `##a`, `@@a`, `&#a`, `x=#fff` | It is after `/`, `#`, `@`, `&` or `=`. |
| `https://a.b/c,#d` | It is in an address with `://`, which goes on to the next space or to the end of its link. |
| `"#" and "@"`, `“#” and “@”` | After a quote, the one that closes it ends that quotation. |
| `\#a`, `\@a` | The backslash is Markdown's. |
| `#️⃣` | The `#` is part of the emoji. |
| `#`, `#/a`, `#""` | It has no name. In `#a//b` only `#a` is a tag. |

Nothing is read in code, HTML, frontmatter, wiki links, or the address and title of a link. A link's text can have them, so `[@ana](address)` is a link with a mention in it.

**A hashtag can have a value**, in parentheses right after it. `#mood(8)` has the `Value` `8`.

- **It ends at the `)` that fits**, so `#a(b (c))` has the value `b (c)`. A parenthesis with a backslash doesn't count.
- **It is as it is written**, with its backslashes and spaces. Nothing in it is read as Markdown, so it can take the mark of a link or of emphasis around it, as code can.
- **It is on one line.** Without its `)`, `#a(b` is a tag and then text. `#a (b)` is too.
- **`#a()` has no `Value`**, but it has the marks.

**A mention has a value only if your application recognizes its whole name.** It is an `Extension` then. Give the names when you open the text, each as its parts:

```js
const options = {mentionExtensions: [['due'], ['schedule', 'due date']]}
const text = '@due(Friday) @schedule/"due date"(x) @ana(**lead**) @due'
const planned = openEditor(module, text, 'markdown', options)
console.log(planned.tree().children[0].children.filter(e => e.kind !== 'Text').map(e => e.kind))
// [ 'Extension', 'Extension', 'Mention', 'Strong', 'Mention' ]
```

- **After any other name, the parentheses are ordinary Markdown.** Upper and lower case count.
- **An `Extension` without its `)` is still being typed.** It ends after its `(`, and the text after that is read as usual. An empty one has both marks and no `Value`.
- **Textify doesn't check a value.** `@due(2027-02-30)` is an `Extension`, and your application says that there is no such day.
- **The names are for as long as the text is open.** To change them, open it again.

In Rust, `Markdown::with_extensions` gives a language with such names. Call it once, and use the result for every document.

### Keep older versions

`openVersions` gives a version of the text that never changes. `apply` returns a new version, and the old one can still be read and edited:

```js
const first = openVersions(module, '- a\n', 'markdown')
const second = first.apply([{from: 0, to: 2, insert: ''}])

console.log(first.slice(), second.slice())
```

Put a version in each state of your editor, and undo needs nothing more.

**Very long lines use a lot of memory.** A version's memory is freed after JavaScript's garbage collector finds that nothing refers to it, and WebAssembly memory never shrinks. In a normal note, 4,000 quick edits stay under 15 MiB. In a note that is one line of 100,000 units, each version has its own copy of that line, and the same edits take about 100 MiB. Edits that change how thousands of lines are read, such as removing the first `>` before a long code block, take about 75 MiB.

## Edit Markdown with Live Preview

[`textify-codemirror`](packages/textify-codemirror/README.md) is a Markdown editor for web pages, built on CodeMirror 6. It shows a note formatted, with its tables, tasks, images and wiki links. When the caret touches an element, its Markdown shows, so what you edit is always the plain text.

Its [README](packages/textify-codemirror/README.md) says how to add it to a page, connect it to your application and change its look.

## Edit together

`textify-yrs` is an optional crate for plain-text collaboration through [Yrs](https://docs.rs/yrs/0.28.2/yrs/). Yrs holds the shared text and merges concurrent edits. Textify follows it with an incremental projection for the editor. Your host sends the updates between peers.

Its [README](crates/extensions/textify-yrs/README.md) has an example, and covers failures and limits.

No other crate depends on Yrs, and neither do the WebAssembly modules. Building only the core doesn't download or compile Yrs. In a checkout, Cargo does need the crates.io index once, because the workspace shares one lockfile.

## YAML errors

`diagnostics()` lists the mistakes in frontmatter, in Markdown and in Mermaid. The language of these tokens is `yaml`. An entry with a mistake doesn't stop the ones below it from being read.

| Kind | What is wrong | Example |
| --- | --- | --- |
| `Unquoted` | A plain value that needs quotes | `title: Launch: the plan`, `owner: @ana` |
| `Unexpected` | Text after a value that has ended, a line that fits nowhere, or the wrong closing bracket | `title: "Launch" plan`, `tags: [a, b}` |
| `WrongEscape` | An escape that doesn't exist | `path: "C:\work"` |
| `WrongIndent` | An entry at a column where none can be, or a tab as indentation | `b: 2` indented below `a: 1` |
| `MissingQuote` | A quote that is never closed | `title: "Launch` |
| `MissingBracket` | A bracket that is never closed | `tags: [a, b` |
| `MissingColon` | A line that is neither an entry nor part of a value | `just text` between two entries |

- **The last three have no width.** `MissingColon` is at the end of the text that lacks it, or before the next line if only that line shows it. The other two are before the line that shows the mistake: the next one that looks like an entry and is indented too little, or the end of the YAML.
- **Two kinds of text are reported though some of the three parsers accept them**, because Textify reads a line without the ones below it:
  - Text in quotes or brackets that goes on with a line that looks like an entry and is indented too little. YAML doesn't allow it. `js-yaml` often accepts it, and so does Mermaid, which uses `js-yaml`. In a list, `saphyr-parser` can accept it too.
  - A key whose `:` is on the next line. `yaml` accepts it.

These mistakes are not reported, though other parsers reject the text:

- a comma that is missing between items in brackets, or one too many, and a second `: ` in one item, such as `{a: b: c}`
- the same key twice
- an alias without its anchor, or a `*`, `&` or `!` without a name
- a `?`, `:` or `%` line where none can be
- an entry at a wrong column past the 15th, or below text that is `Unknown`
- a missing or wrong closing bracket, or text after the last one, when more than 7 brackets were open at the end of a line
- a tab in front of the first entry

## Language limitations

- **JSON:** objects, arrays and values, with recovery from errors. Containers nest up to 128 deep, and a document reports up to 128 problems. It doesn't check for duplicate keys. Most edits stay local, even at the error itself. Some parse the whole document again, such as typing a quote that no later quote or line break ends, or a `[` in a JSON Lines record. The [spec](docs/pipelines/00008-local-damage-edits/spec.md#what-still-parses-the-whole-document) lists them. JSON Lines is read record by record, though each missing comma is an error. A closing bracket that doesn't fit is usually an error of its own. Text after the outermost value is an error too, but it keeps its syntax.
- **Markdown:** CommonMark, with GFM's tables, task lists and strikethrough, GitHub's footnotes, Obsidian's wiki links, and hashtags and mentions. [Markdown](#markdown) lists the differences. A fence holds a diagram when the first word after its marks is `mermaid`, in lower case and before a space, a tab or the end of the line. With more than 127 marks, a fence is always code. The fence and frontmatter report the same errors as the diagram or the YAML alone.
  - A file may start with frontmatter between two `---` lines, read as YAML. It opens on the first line only.
  - Without a line that closes it, there is no frontmatter, and the first `---` is a `Rule`.
- **YAML:** a subset, in the `textify-yaml` crate. Markdown and Mermaid use it for frontmatter. It isn't a language of its own in the editor session or the WebAssembly modules yet.
  - It reads block mappings and sequences, comments, `---` and `...`, block scalars (`|` and `>`), and plain and quoted scalars.
  - A flow collection such as `{a: [1, 2]}` is split into tokens, with no tree inside it.
  - A scalar that continues on the next line has a token on each line. They aren't joined.
  - Anchors, aliases, tags, `?` keys, directives and lines indented with a tab are `Unknown` text, and so is a line with a carriage return that no line feed follows. `Unknown` isn't an error, though the tab before it can be one. What is nested below a `?` key or such a line is `Unknown` too.
  - It reports a mistake only if `saphyr-parser`, `js-yaml` and `yaml` all reject the text. [YAML errors](#yaml-errors) lists what it reports, the two exceptions and what it misses.
  - Values stay text. Textify doesn't decide that `true` is a boolean, and it doesn't process escapes.
  - One line is one node. In `- key: value`, the entries on the lines below are children of the `-` line, though YAML makes them siblings of `key`.
  - `---` and `...` each open a branch. Lines after a `...` are under it until the next marker.
  - As frontmatter, its lines are rows in order, not a tree. The level of each row is its indentation.
  - An indentation or a nesting depth past 255 counts as 255.
- **Mermaid:** mindmaps, Gantt charts, sequence diagrams and flowcharts. Checked against Mermaid 13.0.0.
  - The first line that isn't blank, a comment, a directive or frontmatter is the header. It says which diagram the lines below it are.
  - Before the header, a directive that starts its line takes the lines through `}%%` or the end of the diagram.
  - In a mindmap or Gantt chart, `%%{` needs a directive name. A line like `%%{}` leaves the next topic or task intact. The name and argument can start on later lines. Textify preserves the directive as comments and resumes the diagram, quoted label, icon or Gantt accessibility description.
  - A word argument such as `dark` in `%%{init: dark` can end without `}%%`. A settings object can span lines until `}%%` or the end of the diagram. Unicode line and paragraph separators also end the value. Textify does not validate settings.
  - The headers are `mindmap`, `gantt`, `sequenceDiagram`, `flowchart`, `graph` and `flowchart-elk`. Any other, such as `classDiagram`, keeps every line below it as text, with no errors. So does a line written before the header, which Mermaid rejects. So does `mindmap` or `gantt` followed by a comment, a topic or a statement on the same line, which Mermaid accepts. Statements and comments after `sequenceDiagram` are read, and so are a flowchart's direction and what follows its `;`.
  - Frontmatter starts on the first line. Both `---` delimiters start at column zero and can have trailing whitespace. Mermaid also accepts indented delimiters.
  - Only a closing delimiter ends frontmatter because a diagram header can be a YAML value. An unclosed block reports `MissingDelimiter` at the end of the diagram.
  - A diagram ends at EOF or just before the closing Markdown fence. At EOF, `diagnostics()` can report a missing delimiter without a corresponding token in the tree. A fence carries that missing token before its backticks.
  - A directive can also open after other text on a line. If it continues on the next line, the text before it is read as usual and the directive is a comment. If it closes on the same line, it stays part of the surrounding text.
  - Mermaid removes a directive and joins the text on both sides. Textify doesn't. Text after `}%%` stays in the comment. When the directive spans lines, that text can still close a quoted label, an icon or a Gantt accessibility description, unless it starts with `%%`. When a directive on its own line closes there too, put the closer on another line.
  - An unquoted label or a task that continues after a directive is read without that text, so `a[x %%{…}%%]` over several lines reports a missing `]`.
  - If a word argument is on its own line without `}%%`, other text after it is read as a new line of the diagram.
  - Textify splits lines at LF and CRLF, while Mermaid also splits at lone CR.
- **Mermaid mindmaps:** indentation determines each topic's parent. An incomplete topic like `a[Docs` keeps its children. A blank line, a comment, `:::class` or `::icon(name)` opens no branch. An empty `::icon()` lets the next statement on the same line determine the branch.
  - A topic can be plain text or a shape with an optional ID. IDs can contain spaces and Unicode. Mermaid accepts mixed delimiters such as `a[x)`. A parenthesis can end a description, so in `g[a (b)]` the unexpected text starts at `b`.
  - An unquoted description missing its closer reports `MissingClose` before the line ending. Textify reads and diagnoses the following lines independently. Mermaid can read `a[Docs` and a following `b[API]` as one topic.
  - Quoted descriptions, markdown strings and icons can span lines. The first row holds the start of the description or icon. Continuations are separate rows. A missing terminator can consume all later topics and reports `MissingClose` at the diagram boundary. Repairing it can reparse the whole suffix.
  - Empty quote pairs can precede the actual description. If a quoted description lacks a shape closer, `MissingClose` points just before trailing whitespace or a `%%` comment. In `a{{Docs} %% note` it points just after the first `}`.
  - Double-quoted attributes in tags such as `<b title="(%%)">` can span lines. In `a["<b title="]`, the last quote could also end the label. Textify can read later topics as attribute text. It withholds the end error while the tag is ambiguous, even if a later topic contains a quote.
  - A closed shape with no description reports `MissingLabel`. Whitespace counts as content. Textify keeps unrecognized topics without diagnosing them, including some lines Mermaid rejects, such as `Mindmap ideas`.
  - Mermaid rejects a second topic at the level of the root or above it, and usually a blank line, an icon or a class right above the first topic. Textify accepts them. Mermaid also usually rejects a space at the end of the `mindmap` line. Textify then keeps the lines below as text.
  - Textify keeps lines between two `~~~` lines as literal text. Mermaid treats those markers as topics.
- **Mermaid Gantt charts:** each line is a task, a section, a directive, a comment or blank.
  - A task has a name, a colon, tags (`active`, `done`, `crit`, `milestone` and `vert`), and then up to three fields: an ID, a start and an end. As in Mermaid, one field is the end, two are the start and the end, and three are all of them. A field changes its role when another is added before it.
  - Dates and durations stay text. A start can be `after` and task IDs, and an end can be `until` and task IDs. As in Mermaid, the IDs are the ASCII letters, digits, `_`, `-` and spaces that follow, and the rest of the field is kept as text. So `after a.b` names `a`. Textify doesn't check that a date fits `dateFormat`, or that a task ID exists.
  - The directives are `title`, `dateFormat`, `axisFormat`, `tickInterval`, `todayMarker`, `excludes`, `includes`, `weekday`, `weekend`, `inclusiveEndDates` and `topAxis`. Each has a keyword, and all but the last two have a value.
  - Keywords ignore case, and win over a task name, as in Mermaid. So `Title page :1d` is a title.
  - `;` or `#` ends a task's data, and another task follows on the same line. Mermaid includes the `;` or `#` in that task's name. Textify keeps it apart. At the start of a line, or after a keyword with no value, nothing ends there, so it is part of the name.
  - As in Mermaid, a comment can also start right after a `;` or `#` that ends the data, or after a keyword with no value.
  - Otherwise a line holds one statement. Mermaid also reads a directive or a section after a directive on the same line, as in `weekday monday section S`. Textify reads that as a task, and reports its missing colon.
  - A section holds the lines below it, up to the next section.
  - `click`, `accTitle` and `accDescr` lines are kept as text, and so is a multi-line `accDescr { … }`. A `}` in a full-line `%%` comment leaves the description open. In `% note }` or `%%{}`, the brace closes it.
  - Missing parts are reported: a name, a colon, a field, a target after `after` or `until`, and a directive's value. So are extra fields, and text Mermaid rejects.
  - Some reported lines are accepted by Mermaid: an empty field, as in `T :a1, 2026-12-01,`, a fourth field, `after` or `until` with no task, and a directive with no value. On a line of its own, Mermaid takes the next line as the value. Textify reads every line on its own.
  - Names, fields and values leave out the space around them. Mermaid keeps it in some names.
- **Mermaid sequence diagrams:** each line is messages, a note, a participant, the start or end of a block, another directive, a comment or blank.
  - A message is a `Reference`, an `Arrow`, a `Reference`, a `Colon` and a `Label`. A `+`, `-` or `()` beside the arrow is a `Mark`. All of Mermaid's arrows are read.
  - A participant has an `Id`, and a `Label` after `as`. Where a statement uses it, it is a `Reference`. Mermaid also makes a participant of a name that only a message or a note uses. Textify doesn't list those.
  - A block is a branch, from its first line to its `end`. In it, each `else`, `and` or `option` starts a branch too, a `Section`, with the lines up to the next one. The lines before the first of them are in the block itself. The keyword that opens a block is a `Block`, and its `end` is a `BlockEnd`.
  - At most 6 blocks can be open at once. A deeper one, and the rest of the diagram after it, is text without errors.
  - A `;` ends a statement, and another can follow. A row is a line, and it starts at most one branch. In `end; loop x`, that is the loop's. In `loop x; opt y`, one branch holds what is in both. In `loop x; end` there is none. Indentation means nothing, so it is `Space` and not `Indent`.
  - Keywords ignore case, and win over a participant's name, as in Mermaid. So `A->>end: x` is an error. While `participant` is being typed, `par` opens a block, and the lines below are in it until the next letter.
  - A `#` starts a comment, unless it is part of an entity such as `#58;`, or of a name. As in Mermaid, `participant DB # x` names `DB # x`, but `participant DB # x: y` names `DB`, because a name can't hold a `:`. `%%` starts a comment only at the start of a statement. Entities, `<br/>`, and `wrap:` before a message's text stay in the `Label`.
  - A directive that starts a line and doesn't close there takes the lines through `}%%`, also after a word argument. A statement after a directive on its line is part of the comment, and a closed directive inside a label is part of the label. Mermaid removes only the directive.
  - An `@{` without its `}` takes the lines below it, up to a `}`. So does `accDescr {`.
  - `accTitle`, `accDescr`, `link`, `links`, `properties` and `details` lines are kept as text, and so is what is inside `@{ … }`. An error in them isn't reported. The last four can also be a participant's name, as in `link->>B: x`.
  - Missing parts are reported: an arrow, a colon, a participant, a block's `end`, and the text after `title`. Mermaid takes the next line as that text, also after `A->>title:`. Textify reads each line on its own.
  - Mermaid ignores a `(`, `)`, `/`, `\`, `<` or `>` on its own at the start of a statement. Textify reports it. Mermaid rejects a space at the end of an `autonumber` line, or after the `}` of a participant's settings, unless the diagram ends there. Textify accepts it. In a line with a style such as `style="color:#fff;"`, Mermaid ignores the last `;`, so a message after it is part of the text before. Textify reads two messages.
  - What a statement means isn't checked. Mermaid rejects `deactivate A` when `A` isn't active, a message inside a `box`, and `create participant C` without a message to `C` below it. Textify accepts them.
- **Mermaid flowcharts:** each line is nodes and links, the start or end of a subgraph, another directive, a comment or blank.
  - A line that starts with a node or a link is a `Nodes`. Links can be in other rows too, such as after a `;` in the header or after an `end`, so look for them in all rows. A node's ID is a `Node`. In `e1@{ … }` it can also be a link's ID. A node's shape is an `Open`, a `Label` and a `Close`, and all shapes in brackets are read. In a quoted label, the quotes are part of the `Label`. A class is a `Keyword` (`:::`) and a `Value`.
  - A link is an `Arrow`. With text, it is `Arrow`, `Open`, `Label` and `Close` in `-->|text|`, and `Arrow`, `Label` and `Arrow` in `-- text -->`. An ID before it is an `Id` and a `Mark` (`@`). The `&` between two nodes is a `Mark`. All of Mermaid's links are read.
  - A subgraph is a branch, from its first line to its `end`, and up to 255 can be open at once. `subgraph` is a `Block`, and its `end` a `BlockEnd`. Its name is an `Id`, with its quotes if it has them. Without a title, it is a `Label` when it has a space in it or after it, because Mermaid then makes an ID of its own. It also does that for a subgraph without a name, but it rejects a space after `subgraph` there. A quoted name that goes on in the next line is always a `Label`.
  - `class`, `style` and `click` name nodes as `Reference`, and `class` can also name a link. What else they hold is a `Value`, and so is what `classDef`, `linkStyle` and `direction` hold. A `;` in the arguments of a callback ends the statement, unless it is in quotes.
  - A `;` ends a statement, and another can follow. As in a sequence diagram, a row is a line and starts at most one branch, and there is no `Indent`.
  - Keywords have one case, as in Mermaid, and can't be a node's ID. So `A --> end` is an error, and `A --> End` isn't. While `endpoint` is being typed, `end` closes a subgraph until the next letter.
  - A subgraph's name can have most keywords, but not `click`, `call`, `href` or `default`, or an `end` as the last word on its line. So `subgraph Back end` is an error, and `subgraph "Back end"` isn't. Mermaid takes the next line into such a name, and then rejects most charts.
  - A link can end one line, or start the next one, also with blank lines or comments between. If no node follows, `MissingId` is where the next statement starts. After `-->|text|` or `&`, the node has to be on the same line, as in Mermaid. The `|text|` has to be on its arrow's line, and so does a link's ID, as in `e1@-->`. Mermaid lets them be on another.
  - Text without quotes ends on its line, in a shape and on a link. Mermaid lets it go on in the next line. Textify reports the missing mark, so that a label someone is typing doesn't take the lines below. A quoted label can span lines, and its later lines are `Literal`. What closes it has to be on the line of its last quote. A tag with quoted attributes has to end on its line.
  - `accTitle`, `accDescr` and what is inside `@{ … }` are kept as text. An error in them, or in a `Value`, isn't reported.
  - A `%%` comment has a line of its own. After a statement, Mermaid rejects it, and Textify reports it. After `subgraph` and a space, it is the name. Mermaid reads a line with only `%%` as a node.
  - A directive that starts a line and doesn't close there takes the lines through `}%%`, also after a word argument. A label or a link that it interrupts goes on in the line below it. What follows a directive on its line is part of the comment, so it can't hold a link or close a label. Mermaid removes only the directive.
  - Mermaid reads a whole line as a direction when `direction TB` is anywhere in it, and drops the rest. Textify reads a direction only where a statement starts.
  - Mermaid takes the next line for what is missing after `click A`. Textify reads each line on its own, and reports it.
  - Mermaid rejects some lines that Textify accepts: a space at the end of the line in `class` and `click`, or after a subgraph's `[title]`; two spaces after the name in `click A  f`; a label that starts with `-` in `((…))`; an `@` in the first word of a label in `>…]`, as in `A>me@x.com]`; a statement after a color and a `;`, as in `style A fill:#fff; A --> B`; and an emoji, some punctuation or some letters of other scripts in an ID, as in `A—B`.
  - Mermaid accepts more text after a quoted subgraph's name, as in `subgraph "a" b`, and a `^` in the name. Textify reports them.
  - Mermaid also closes `[/` and `[\` with `]]` or `)]`, and `(-` with `))`. Textify reports that.
  - A diagram inside a flowchart, `mermaid id["Title"] { … }`, isn't read. It is new in Mermaid 13, and Textify reports errors in it.
  - What a statement means isn't checked, such as whether a class or a link's number exists.

Text a parser doesn't understand is kept as written.

## Project map

Rust crates, grouped by responsibility in `crates/`:

- **`engine/`**
  - **`textify-syntax`**: lexer and language traits, syntax trees and text pages.
  - **`textify-editor`**: the text buffer, transactions and position maps. Syntax is optional.
- **`languages/`**
  - **`textify-json`**: JSON.
  - **`textify-markdown`**: Markdown, with optional embedded Mermaid and YAML frontmatter.
  - **`textify-mermaid`**: Mermaid mindmaps, Gantt charts, sequence diagrams and flowcharts, with optional YAML frontmatter.
  - **`textify-yaml`**: a YAML subset.
- **`extensions/`**
  - **`textify-yrs`**: optional collaboration through Yrs.
- **`adapters/`**
  - **`textify-session`**: picks a language at run time. Builds `editor.wasm`.
  - **`textify-adapter`**: syntax inspection. Builds `syntax.wasm`, `lines.wasm` and `json.wasm`.
- **`tooling/`**
  - **`textify-bench`**: the code the benchmarks measure. No other crate uses it.

In `packages/`:

- **`textify-wasm`**: the private JavaScript package `@mempipe/textify`.
- **`textify-codemirror`**: a Markdown editor with Live Preview for CodeMirror. It is the only package that depends on a UI library.

In `examples/`:

- **`codemirror`**: a page with the Live Preview editor, and with editors that Textify highlights. Nothing depends on it.

[`benchmarks/`](benchmarks/README.md) builds, runs and reports the benchmarks.

[Architecture](docs/architecture.md) explains what each group is for and which crates may depend on which.

## Development

Run one task everywhere, or in one project:

```bash
moon run :format
moon run :lint
moon run :test
moon run textify-json:test
moon run textify-wasm:test
```

`textify-wasm:test` builds the WebAssembly modules first. The `format` task only checks. To fix formatting, run `cargo fmt --all`.

### Measure performance

```bash
moon run benchmarks:run
```

This times the editor natively and in WebAssembly, and counts the memory it uses. It only runs when you ask for it. The [benchmark guide](benchmarks/README.md) explains the results and how to compare with older engines, and [`benchmarks/results`](benchmarks/results) has a recorded baseline.

### When CI fails

CI checks every pull request and every push to `main` with one command. You can run the same one:

```bash
moon ci --force
```

It runs every check, including the tests in release. `--force` ignores moon's cache, so every task really runs.

The summary at the end of the CI log names each failed task, such as `fail RunTask(textify-json:test)`. Run that task alone:

```bash
moon run textify-json:test --force
```

If it passes for you but fails in CI:

- **Update your branch.** CI tests a pull request as if it were already merged into `main`.
- **Try a fresh clone.** CI starts from one, with the steps in [Set up a clone](#set-up-a-clone).
- **Check the platform.** CI runs on Linux.

[AGENTS.md](AGENTS.md) has the project's boundaries and the checks to run before handing off a change.

[CHANGELOG.md](CHANGELOG.md) lists what is in each version and how to move from 0.4.

## Contributing

Before submitting a pull request, read [how to contribute](CONTRIBUTING.md)
and the [Textify Contributor License Agreement](CLA.md).

## License

Copyright (C) 2026 Mempipe Pte. Ltd.

Textify is licensed under the [GNU Affero General Public License, version 3 only](LICENSE) (`AGPL-3.0-only`).
