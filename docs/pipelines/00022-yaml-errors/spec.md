# Decisions

### D1 — A line that looks like an entry ends a quote or a bracket that was forgotten

When a line that is indented too little starts with `name:`, `? name` or `- `, Textify reports
the missing quote or bracket before it, and reads the line as an entry. The mistakes below it
are still found.

- Textify reads a line without the ones below it, so it can't look for a quote further down.
- YAML doesn't allow such a line inside quotes or brackets, but `js-yaml` often accepts it. In a
  list, `saphyr-parser` can accept it too. This is the first exception to the intent's rule that
  all three must reject the text.
- Mermaid uses `js-yaml`, so it accepts JSON that is pasted below `config: {` without indentation.
  Textify reports a missing bracket there. None of the 5,284 real frontmatter blocks has this.
  An exception for quoted names would miss brackets that really were forgotten.
- A line that doesn't look like an entry goes on with the text in quotes or brackets.

### D2 — Seven kinds of error

Four have text: `Unexpected`, `Unquoted`, `WrongEscape` and `WrongIndent`. Three are places
where something is missing: `MissingQuote`, `MissingBracket` and `MissingColon`. The
[README](../../../README.md#yaml-errors) says what each is for.

- The kind says how to fix it. `title: Launch: the plan` needs quotes, and `title: "Launch" plan`
  needs its text moved inside them.
- What Textify doesn't read stays `Unknown`, and is never an error. So an application can tell
  "wrong" from "not read".
- A missing quote or bracket is reported where the text stops making sense, not where the
  quote opened. The lexer can't go back to an earlier line. An error at the quote would also
  need an edit further down to change that line.

### D3 — Each line remembers which columns are open

The state between lines is seven bytes: four for the open columns, and three for what the last
line was in the middle of. A column up to the 15th has two bits, for names and for dashes.

**This costs memory, and the intent asks for none. The operator accepted the cost.** In WebAssembly each line of Markdown and
Mermaid takes 8 bytes more, also in a note without frontmatter. That is 4 KB for a note of 500
lines, and 2 to 5% of the whole document. In Rust on a 64-bit computer a line of Markdown is as
large as before, and one of Mermaid is 8 bytes larger. The numbers are in [the plan](plan.md).

The other way is to remember only the innermost column. That fits in the three bytes of `main`
and costs no memory. It catches every example in the intent's table, but not an entry that goes
back to a column where nothing is open:

```yaml
config:
    theme: dark
  look: classic
```

We tried it on 100,000 random typos in real files. All three parsers rejected 18,308 of them.
Textify reports 95.3% with all columns, and 90.9% with one. Neither reports an error in the
real files that are valid.

A missed mistake leaves someone with a broken file and no hint. The memory is too little to
notice.

### D4 — Below what isn't read, nothing is an error until a line that is surely outside it

After a `?` key, an alias used as a key or a line indented with a tab, deeper lines are
`Unknown` too. Reading starts again at an entry in a column that was open before.

- Textify doesn't know what such a line started, so it can't say what fits below it.
- Some mistakes there are missed. A false error would be worse.
- A tag or an anchor in front of a value doesn't do this. The value after it is read.

### D5 — A line without a colon is reported, also when the colon is on the next line

```yaml
title: Plan
description
  : A text
```

`yaml` accepts this, and the other two reject it. Textify reports a `MissingColon`. This is the
second exception to the intent's rule.

- It has the same cause as D1. The line has to be read before the next one is known.
- Without it, `just text` between two entries couldn't be reported, and that is in the intent.
- None of 7,318 real files has this. Of the 100,000 random typos, 25 made it.

### D6 — The form in the editor reads around a mistake

Frontmatter with a mistake now has other tokens than before, so the Live Preview form had to
follow. A property with a mistake is shown as it is written and can't be edited in a field. The
ones around it can. Without this, a field would have deleted a wrong line below a `|` text.
Showing the errors in the editor stays out, as the intent says.
