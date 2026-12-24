# Nest Markdown headings and the diagrams in fences

### D1 — A line can end branches without opening one

Proposed: awaiting operator approval.

A line could open a branch at a level, or stay in the innermost one. So text
after a fence would have landed in the fence. Now a line that opens no branch can
also have a level. The branches at that level and deeper end before it.

In Markdown:

| Line | Level |
| --- | --- |
| Heading | 1 to 6, its number of `#`. Opens a branch |
| Opening fence | 7. Opens a branch |
| Text and blank lines outside fences | 7 |
| Closing fence | 8 |
| A diagram's topics and sections | 8 and up. Each opens a branch |

A line in a fence without a level stays where it would in a diagram of its own.

The tree still follows from the lines alone, so an edit doesn't have to remember
which branches have ended. One rule comes with it: after a line that has a level
but opens nothing, the next line must be at that level or a lower one. When
unchanged lines are put back after an edit, the engine finds their place with a
binary search, which needs levels that never go up between siblings. Debug builds
check the rule.

Two other ways were rejected:

- **The closing fence ends the group itself.** The lines after it would have no
  level, which breaks that search. An edit right after a fence would also have to
  find out that the fence is closed.
- **Every text line opens a branch.** This needs no change in the engine, but
  each line of text would then be in a group of its own.

### D2 — The level can use the lexer's state before the line

Proposed: awaiting operator approval.

A blank line in a code block has the same token as a blank line in text. One
stays in the fence, and the other leaves it. The lexer knows which is which, and
the engine already keeps its state before every line. So `Language::level`
receives that state.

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
