---
status: draft
---

# Read a Mermaid diagram in any fence that names it

## Problem

Textify reads a diagram in Markdown only when its fence opens with exactly
` ```mermaid `. In any other form the diagram is plain code, without topics, tasks or
errors. So an outline or a live chart loses it, and nothing says why. One space at the
end of the line is enough, and an editor doesn't show it.

| Opening line | Textify | GitHub | Obsidian |
| --- | --- | --- | --- |
| ` ```mermaid ` | a diagram | a diagram | a diagram |
| ` ```mermaid ` with a space after it | code | a diagram | a diagram |
| ` ``` mermaid ` | code | a diagram | a diagram |
| ` ```mermaid title=Plan ` | code | a diagram | a diagram |
| ` ````mermaid ` | code | a diagram | a diagram |
| `~~~mermaid` | code | a diagram | a diagram |
| ` ```Mermaid ` | code | Mermaid | code |

This is [#93](https://github.com/mempipe/textify/issues/93).

## Proposed outcome

An editor can show a diagram in every fence that names one. This is true when:

- A fence holds a diagram when the first word after its marks is `mermaid`, with
  backticks or tildes, and with three or more of them. Upper case counts too.
- The word ends at a space, a tab or the end of the line. So `mermaidx`, `{mermaid}` and
  `mermaid{theme: dark}` are still code.
- The diagram ends as code does: at a line with the same mark, and at least as many. In a
  fence of four backticks, a line of three is part of the diagram.
- What comes after the first word has a token, so that an application can read it.
- A diagram reads the same in each form, with the same errors.
- This also holds for a fence in a quote, a list item or a footnote.
- After a stream of random edits, the tree matches a fresh parse. The edits change one
  form into another, and change the closing line.
- A plain ` ```mermaid ` fence costs no more than on `main`, in time and memory. Module
  size is measured too.
- The README and the changelog describe the rule.

## Affected users and systems

Developers building editors on Textify, with CodeMirror now and on iOS and Android
later. Nothing is published yet.

The other forms are rare. In 21,352 Markdown files on one machine, all 129 diagrams open
with exactly ` ```mermaid `. GitHub's search finds each of the forms with `~~~` and with a
space before the name in about 14,000 files.

## Constraints

- **How the others were checked.** Obsidian is 1.15.1, and its rules were read in its
  code. For GitHub, one public file or more for each of `~~~mermaid`, ` ``` mermaid `,
  ` ```mermaid title=… ` and ` ````mermaid ` was rendered, and each had a diagram. The
  space at the end and the upper case were only sent to GitHub's Markdown API. It names
  both as Mermaid, but it doesn't say whether the page draws them.
- **Upper case follows GitHub.** Obsidian shows ` ```Mermaid ` as code. Someone who types
  it means a diagram.
- Leave out reading what comes after the name, such as `title=Plan`. An application does
  that.

## Open questions

None.
