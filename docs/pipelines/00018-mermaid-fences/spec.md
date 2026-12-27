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
- An opening line has one token more, which takes time: about 20 ns for each diagram in
  WebAssembly. A note of nothing but diagrams of one topic opens 2 to 3% slower than on
  `main`, and other notes at most about 1%. A copy that kept `MermaidFence` for the plain
  form was as fast as `main`. The intent asks for no more time than on `main`, so approving
  this decision accepts that.
- The other way was to keep `MermaidFence` for the plain form only. A fence would then
  have two forms, to save those 20 ns.

### D2 — A diagram's fence is remembered in one byte

Proposed: awaiting operator approval.

An open diagram now has to remember its marks, as open code does. Kept simply, that grew
the state of every line in a note, also in notes without a diagram. In WebAssembly, a
note of 100,000 lines took 2 to 7% more memory. With one byte for it, the state is as
large as before.

One byte holds up to 127 marks. **A fence of more is code, also if it names Mermaid**, as
it is on `main`. So nothing below it is read wrongly. In 21,327 Markdown files on one
machine, the longest of 168,580 fences has 13 marks.
