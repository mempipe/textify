# Read the syntax tree from an editor session

`tree()` returns the whole syntax tree. An application can follow it from a
section to its tasks, or from an object to its members.

### D1 — Return the whole tree, already nested

Proposed: awaiting operator approval.

JavaScript gets one object, the document. Lines and groups have `children`, and
tokens don't. That also tells a Gantt section's line from its keyword, which
are both called `Section`.

Three other shapes were considered. The first two were tried in prototypes that
built the outline of one mindmap, with 4,771 topics in 100,153 units. The times
include building the outline in JavaScript, in Node 24 on an Apple M2 Pro. They
are rough, and the prototypes weren't kept.

- **Ask for one node's children at a time.** It took 35 ms, against 3 to 4 ms for
  the nested tree. It also needs a way to name a node, and names go stale after
  an edit.
- **A flat list with depths.** It took about 4.5 ms, and every application has to
  rebuild the tree from it.
- **Only a range of the tree.** An outline and a chart read all of it. A range
  needs rules for groups that are cut in two, and for missing syntax at its ends.

Rust gives the flat list with depths. It is the same tree in the same order, and
it can cross to another language in one buffer, as it does to JavaScript.

An application that shows only a few items of a very long list still reads them
all. For 100,000 units of JSON that takes about 2 ms.

Topics can be nested thousands deep, so reading a line language's tree uses a loop
and not recursion. JSON stops at 128 levels. Reading its tree there takes as much
stack as reading its tokens, about 24 KB in a release build.

### D2 — Leave the error for what a diagram never closes out of the tree

Proposed: awaiting operator approval.

A quoted label, an icon, a Gantt description or frontmatter can be left open until
a Mermaid diagram ends. `tokens` and `diagnostics` then report what is missing, at
the end of the text. The parser doesn't put that error in its tree, so `tree()`
doesn't have it either.

Adding it would need a place in the tree that the parser never chose. An outline
doesn't need it, and an application that shows errors asks `diagnostics`.

All other missing syntax is in the tree, also at the end of the text, such as the
end date of a last Gantt task. So is a missing bracket in JSON, and what a diagram
never closes before its closing Markdown fence.
