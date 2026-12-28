# Decisions

### D1 — A line of nodes and links is one flat row

Proposed: awaiting operator approval.

The tree of `A[Start] --> B & C` is a `Nodes` line with these tokens:

```text
Node(A) Open([) Label(Start) Close(]) Arrow(-->) Node(B) Mark(&) Node(C)
```

- Messages in a sequence diagram and tasks in a Gantt chart have this form too. A row is a
  line, and only blocks have branches.
- An application gets the links by reading the tokens in order. A `&` joins the nodes beside
  it, and an arrow links the nodes before it with those after it.
- A node's ID has a token of its own, `Node`. Without it, a line such as `A[x]` would have the
  same tokens as a mindmap's topic, and a row's kind follows from its tokens alone.
- A node has no line that declares it. `A[Start]` can come after `A --> B`, or twice. So
  `Node` is the ID wherever links or shapes are, and `Reference` where `class`, `style` or
  `click` names it. An editor that renames a node changes both.
- These say where a name is, not what it names. In `e1@{ animate: true }` and `class e1 hot`,
  `e1` can be a link's ID. Only the whole chart tells.
- A line's kind comes from what it starts with, so a `Header`, a `Block`, a `Directive` or a
  `Trivia` can have links too, as in `end A --> B`.

### D2 — A link can go on in the next line, as in Mermaid

Proposed: awaiting operator approval.

Mermaid reads this as one link from `A` to `B`, and draws it without an error:

```text
A -->
B
```

A line's state remembers whether the last statement ended with a node or a link. So Textify
reports no error here, and none for a line that starts with a link.

- While someone types `A -->` above `B --> C`, there is no error, because the text is valid. If
  no node follows, the missing one is reported where the next statement starts, or at the end.
  Mermaid reports it there too.
- The other way is to read every line on its own. That is simpler, and an unfinished link
  always has its error on its own line. But it reports an error in charts that Mermaid draws.
- An application has to join the lines, by reading the tokens on from one row to the next.
- Only a whole arrow can end a line. A link's ID, or its text in `-- text -->`, has to be on
  the line of the arrow that follows it. Mermaid lets it end a line too. That is rare, and a
  line's state would need to say which part of a link is next.
