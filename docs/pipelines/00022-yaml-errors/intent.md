---
status: in-progress
---

# Report mistakes in YAML frontmatter

## Problem

A mistake in frontmatter makes the whole block unreadable to other tools. Textify reads
the same text and reports nothing. So a person or a model that wrote the file isn't told
what to fix, and has to run a second parser to find out.

The mistakes below were given to three YAML parsers and to Textify. `saphyr-parser` 0.4.1,
`js-yaml` 4.3.2 and `yaml` 2.9.0 reject every one. Textify reports none of them.

| Mistake | Example |
| --- | --- |
| A colon and a space in a plain value | `title: Launch: the plan` |
| Text after a closing quote | `title: "Launch" plan`, `title: 'Ana's plan'` |
| A quote that is never closed | `title: "Launch` |
| A bracket that is never closed, or closed by the wrong one | `tags: [a, b`, `tags: [a, b}` |
| Text after a closing bracket | `title: [Draft] plan` |
| An entry indented where it can't be | `b: 2` indented below `a: 1` |
| A tab as indentation | a tab before `b: 1` |
| A line that isn't an entry | `just text` between two entries |
| A value that starts with `@` or `` ` `` | `owner: @ana` |
| An escape that doesn't exist | `path: "C:\work"` |

Textify also misreads some valid YAML, which [#21](https://github.com/mempipe/textify/issues/21)
and [#101](https://github.com/mempipe/textify/issues/101) list. If it reported errors today,
some would be false. A model told to fix them would break a file that was right.

This is [#26](https://github.com/mempipe/textify/issues/26).

## Proposed outcome

An application can list what is wrong in frontmatter, with the place of each mistake, and
trust that each one is real. This is true when:

- **Every mistake in the table is reported**, with a kind and an exact range. The kind says
  what is wrong, such as a quote that isn't closed. The range is where to fix it.
- **One mistake doesn't hide the next.** After an entry with a mistake, the entries below it
  are read as before, and their own mistakes are reported.
- **Valid YAML has no errors.** This includes what Textify doesn't read, such as anchors,
  aliases, tags and `?` keys.
- **A quoted value may continue on the next lines.** YAML allows it, so Textify has to read it
  to know which quotes are never closed.
- **The four inputs of #21 are read as YAML reads them**, and so are the two of #101.
- **Markdown and Mermaid report the same errors** for the same frontmatter, in Rust and in
  WebAssembly.
- **A mistake stays in the frontmatter.** Once its last `---` is there, the note or the diagram
  below is read the same with and without the mistake.
- After a stream of random edits that make and repair these mistakes, the tree and the errors
  match a fresh parse.
- An edit outside the frontmatter doesn't parse it again.
- Opening and editing a valid file costs what it does on `main`, in time and memory. Module
  size is measured too.
- The README lists the errors, and the mistakes that other parsers reject and Textify doesn't
  report.

## Affected users and systems

Applications that show errors to a person, or give them to a model to fix. Developers
building editors on Textify. Nothing is published yet.

Mistakes are rare in files that are already in use. Of 5,285 different frontmatter blocks in
Markdown files on one machine, `js-yaml` and `yaml` reject the same 4. In 3 of them, a plain value has
a colon and a space in it. The other 5,281 are a good test for false errors.

## Constraints

- **A false error is worse than a missed one.** Report a mistake only when all three parsers
  reject the text. For example, `yaml` accepts `note: *important*` and the other two don't,
  so it isn't reported.
- Leave out what a value means:
  - the same key twice, which `saphyr-parser` accepts and the other two reject
  - keys that Mermaid or an application doesn't know
- Leave out YAML as a language of its own in the editor session and the WebAssembly modules.
- Leave out showing the errors in the Live Preview editor. It can be the next step.

## Open questions

None.
