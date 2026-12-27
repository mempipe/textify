# Plan

1. Try the unusual cases in Obsidian, and find its rule (D1). Done.
2. Read wiki links and embeds, and let an address win (D2, D4). Done. The change is in
   `inline.rs`. No line stores anything new, so an edit does the same work as before.
3. Add the kinds to the session and to JavaScript. Done.
4. Update the CodeMirror example and the README. Done.
5. Measure typing and module size against `main`. Done.

## Verified

- **Obsidian's cases, and an address against brackets:**
  `cargo test -p textify-markdown --test blocks`.
- **An edited document matches a fresh one:** the random edits in the same file now
  add and remove `[[`, `]]`, `![[`, `#` and `\|`, and start from a text with wiki links
  and with brackets inside links.
- **The official examples:** `cargo test -p textify-markdown --test commonmark`. 642 of
  652 pass, as before. Example 512 now passes, and 559, `[[*foo* bar]]`, no longer does.
- **Every check in the repository:** `moon check --all`.
- **The minimum Rust version:** `cargo +1.88 test --workspace --exclude textify-yrs --locked`.
- **Random text:** a million short texts, most of it brackets and other marks. Each
  tree was whole, and no link was in a link. An autolink such as `<https://a.b>` wasn't
  counted: it can be in a link, as in cmark and on `main`. In 300,000 of them, every difference from
  `main` was a wiki link or an address that wins. This was done once, and no test
  keeps it.
- **Text made to be slow:** 42 forms such as `[[a`, `[a [b](` and `[a [b]](u)`, each
  with 6 endings, and 9 nested ones. For 8 times the text, reading took at most 11
  times as long, and at most 26 ms for 200,000 units. The slowest is `![*` nested,
  which takes 25 ms on `main`. This was also done once.
- **Speed and size:** the results are in
  [#102](https://github.com/mempipe/textify/pull/102).

Not verified: the CodeMirror example wasn't looked at in a browser. Its tests pass.
