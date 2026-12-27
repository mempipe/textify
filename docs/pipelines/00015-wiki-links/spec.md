# Read wiki links and embeds in Markdown

### D1 — Obsidian's rule is where a wiki link starts and ends

A wiki link is `[[`, at least one character, and the first `]]` after that. It is on
one line, and has no second `[[` in it. About 130 texts were tried in Obsidian
1.15.1, and this rule fits them, apart from what is below. `wiki_links` in
[`tests/blocks.rs`](../../../crates/languages/textify-markdown/tests/blocks.rs) keeps
the ones that show something different from the others.

Three things in Obsidian are left out:

- **Emphasis can end inside a wiki link there.** In `*[[a*b]]*` it reads `*[[a*` as
  emphasis. It does the same to ordinary links and to code, so this is how it reads
  emphasis, and not a rule about wiki links. Here a wiki link is read first, as
  CommonMark does for every link.
- **It doesn't see the wiki link in `[a][[b]]`.** It shows `[a][b]]`, and so loses a
  bracket. Here that is a link and a wiki link.
- **It tidies the name of the page.** It removes the spaces around it, and a `\` at
  its end. The tree gives the text as it is written, and an application can do this.

### D2 — A link with an address wins over every link without one

> 1. `[a [b][c]](address)` has a link with a label inside a link with an address.
>    Which one wins? CommonMark's answer depends on whether `c` is defined, and
>    Textify doesn't look that up.

The link with the address wins, as in Obsidian, also when `c` is defined. So there
is one rule for `[b]`, `[b][]` and `[b][c]`: they have no address, and give way to a
link that has one. CommonMark differs only when `c` is defined.

D4 says how it is read.

### D3 — An image's text can hold a wiki link

> 2. May an image's text hold a wiki link, as in `![a [[Page]]](address)`? It may hold
>    an ordinary link today. Obsidian shows only the image, but its editor marks the
>    wiki link.

It may, as it may hold an ordinary link. An application that shows the image uses
only the text in it, and an editor can mark the link.

### D4 — Emphasis is paired when all links are known

Proposed: awaiting operator approval.

A link without an address can stop being one, when a link around it turns out to
have an address. Emphasis depends on this. In `[*a [b* c]](address)` it goes over the
inner brackets only because they aren't a link. So the text is read once, links that
lose are dropped, and `*`, `_` and `~` are paired after that.

A label stays a label when its link loses. This differs from CommonMark when the
label isn't defined:

- **What is in the label is plain text.** In ``[a [b][`c`]](y)`` the `c` isn't code. In
  `[*a [b][c*] d](y)` the second `*` doesn't end the emphasis.
- **An address after it is text.** `[a [b][c](x) d](y)` is one link to `y`. CommonMark
  reads a link to `x` in it.

Two other ways were rejected:

- **Read the text of the outer link again, without the inner links.** This was built
  first. The second time, marks in a label were seen that the first time had passed
  over. This gave a link in a link, elements that ended after their parent, and a
  crash.
- **Remove only the inner link.** This gets the emphasis above wrong.
