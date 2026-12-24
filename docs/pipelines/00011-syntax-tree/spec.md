# Read the syntax tree from an editor session

`tree()` returns the whole syntax tree. An application can follow it from a
section to its tasks, or from an object to its members.

### D1 — Return the whole tree, already nested

Proposed: awaiting operator approval.

JavaScript gets one object, the document. Lines and groups have `children`, and
tokens don't. That also tells a Gantt section's line from its keyword, which
are both called `Section`.

Three other shapes were measured on the outline of a mindmap with 4,771 topics:

- **Ask for one node's children at a time.** It took about ten times as long.
  It also needs a way to name a node, and names go stale after an edit.
- **A flat list with depths.** It took about 1.5 times as long, and every
  application has to rebuild the tree from it.
- **Only a range of the tree.** An outline and a chart read all of it. A range
  needs rules for groups that are cut in two, and for missing syntax at its ends.

Rust gives the flat list with depths. It is the same tree in the same order, and
it can cross to another language in one buffer, as it does to JavaScript.

An application that shows only a few items of a very long list still reads them
all. For 100,000 units of JSON that takes about 2 ms.

The tree is read by recursion. In WebAssembly, a mindmap with 2,000 topics, each
inside the one before, still works. One with 4,000 throws, and the session can't
be used after that. Indentation alone makes that a text of 8 million units, so it
is left as it is.

### D2 — Leave errors at the end of a diagram out of the tree

Proposed: awaiting operator approval.

When a Mermaid diagram ends before something is closed, `tokens` and
`diagnostics` report it at the end of the text. The parser doesn't put that error
in its tree, so `tree()` doesn't have it either. Frontmatter, a quoted label, an
icon and a Gantt description can all be left open like this.

Adding it would need a place in the tree that the parser never chose. An outline
doesn't need it, and an application that shows errors asks `diagnostics`. In JSON,
and in a diagram before a closing Markdown fence, missing syntax is in the tree.
