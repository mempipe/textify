# Nest Markdown headings and the diagrams in fences

### D1 — A line can end branches without opening one

Proposed: awaiting operator approval.

A line could open a branch at a level, or stay in the innermost one. So text
after a fence would have landed in the fence. Now `Language::place` gives one of
three answers for a line:

- `Stays`: it is in the innermost branch.
- `Opens(level)`: the branches at that level and deeper end, and a new one opens.
- `Ends(level)`: those branches end, and none opens.

A language whose lines only stay or open can keep implementing `Parser::branch`,
as Mermaid and YAML do. `place` uses it unless the language says otherwise.

In Markdown:

| Line | Place |
| --- | --- |
| Heading | Opens 1 to 6, its number of `#` |
| Opening fence | Opens 7 |
| Text and blank lines outside fences and frontmatter | Ends 7 |
| Closing fence | Ends 8 |
| A diagram's topics and sections | Opens 8 and up |

Every other line stays.

The tree still follows from the lines alone, so an edit doesn't have to remember
which branches have ended. One rule comes with it: after a line that ends
branches, the next line can't stay, and its level can't be higher. When unchanged
lines are put back after an edit, the engine finds their place with a binary
search, which needs levels that never go up between siblings. Debug builds check
the rule among the lines they parse. So a language that breaks it fails on a
fresh parse, but an edit doesn't check the unchanged lines beside it.

Three other ways were rejected:

- **The closing fence ends the group itself.** The lines after it would have no
  level, which breaks that search. An edit right after a fence would also have to
  find out that the fence is closed.
- **Every text line opens a branch.** This needs no change in the engine, but
  each line of text would then be in a group of its own.
- **A second hook for the level of a line that opens nothing.** Two hooks would
  answer one question, and could disagree.

### D2 — A line's place can use the lexer's state before it

Proposed: awaiting operator approval.

A blank line in a code block has the same token as a blank line in text. One
stays in the fence, and the other leaves it. The opening and closing lines of a
fence have the same line kind too. The lexer knows which is which, and the engine
already keeps its state before every line. So `Language::place` receives that
state.

Nothing changes for applications, and nothing is stored twice. Two other ways
were rejected:

- **Name the blank line `Code`.** Applications would see another token, which the
  intent rules out.
- **Keep a flag in the parser.** That is a second copy of what the lexer knows,
  like the header flag that D3 removes.

### D3 — The header line has its own token

The Mermaid lexer emits `Header` for the line that names the diagram. The parser
reads the header from the token and keeps no state, and neither does Markdown's.

The line kind is also called `Header`, as `Section` already is both. In
`openOutline`, which puts both in one list, the token is `HeaderText`.

00001 D1 says the parser can keep its header flag. That allowed the flag and
didn't require it. The rest of 00001 D1 still holds.

The outline adapter's dump listed the parser's state before and after each line.
It no longer does, because there is none.
