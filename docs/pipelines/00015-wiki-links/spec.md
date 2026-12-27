# Read wiki links and embeds in Markdown

### D1 — Obsidian's rule is where a wiki link starts and ends

Proposed: awaiting operator approval.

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

Proposed: awaiting operator approval.

> 1. `[a [b][c]](address)` has a link with a label inside a link with an address.
>    Which one wins? CommonMark's answer depends on whether `c` is defined, and
>    Textify doesn't look that up.

The link with the address wins, as in Obsidian, also when `c` is defined. So there
is one rule for `[b]`, `[b][]` and `[b][c]`: they have no address, and give way to a
link that has one. CommonMark differs only when `c` is defined.

The text of such a link is read a second time, without links that have no address.
Emphasis has to be read again too, because it can now go over the brackets, as in
`[*a [b* c]](address)`. No text is read more than twice, because a link can't be in
another. The other way was to remove only the inner link. That is less code, and
gets this emphasis wrong.

### D3 — An image's text can hold a wiki link

Proposed: awaiting operator approval.

> 2. May an image's text hold a wiki link, as in `![a [[Page]]](address)`? It may hold
>    an ordinary link today. Obsidian shows only the image, but its editor marks the
>    wiki link.

It may, as it may hold an ordinary link. An application that shows the image uses
only the text in it, and an editor can mark the link.
