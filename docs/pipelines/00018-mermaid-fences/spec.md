# Decisions

### D1 — A diagram's fence has the tokens of any fence

Proposed: awaiting operator approval.

The opening line is a `CodeFence` for the marks and an `Info` for the rest, with an
`Indent` if there is space between them. The one token `MermaidFence` is gone, also from
the plain ` ```mermaid `.

- There is one form for every fence. An application reads the language from the first word
  of `Info`, and what comes after it, such as `title=Plan`, from the same token.
- An application that looked for `MermaidFence` looks for a line of the diagram, or reads
  `Info`. Nothing is published yet, so this breaks nobody.
- The other way was to keep `MermaidFence` for the plain form only. A fence would then
  have two forms, for no gain.

### D2 — A fence is remembered in one byte, and a table's columns in another

Proposed: awaiting operator approval.

An open diagram now has to remember its marks, as open code does. Kept simply, that grew
the state of every line in a note, also in notes without a diagram. In WebAssembly, a
note of 100,000 lines took 2 to 7% more memory.

So a fence has one byte, and a paragraph counts the columns of its last line in one byte
instead of two. The state is as large as before. The cost is at sizes that nobody writes:

- A fence of more than 127 marks closes at 127.
- A table's first two lines must have the same number of columns. From 255 columns, they
  count as the same.

Both limits were 65,535 before. A longer fence or a wider table is still read. In 21,327
Markdown files on one machine, the longest of 168,580 fences has 13 marks, and the widest
table has fewer than 20 columns.
