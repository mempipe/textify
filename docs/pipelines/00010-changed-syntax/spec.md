# Say what syntax an edit changed

After an edit, an application asks `changed()` which parts of the text to read
again. Everything else is the same as before, only moved.

### D1 — Report what the parser read again, not exactly what changed

After an edit, the parser reads only part of the text again. `changed()` lists
those parts.

- **It never misses a change.** It can include tokens that stayed the same, such
  as the rest of a line.
- **There can be several parts.** Delete the first `[` of a long JSON list, and
  the last `]` becomes an error too. Both places are listed, without the records
  between them.
- **A part can be empty.** When a list has lost its `]`, the error is at the end
  of the text, where there is nothing to read.

An exact list would need a comparison of old and new tokens after every edit.
The parser already knows what it read. Listing that adds no measurable time to
an edit, and about 100 to 130 bytes to each version that is kept.

**Every edit is now parsed.** Both parsers used to skip an edit that put back
the same text, such as pasting `Box` over `Box`. That goes wrong here:

1. The application remembers where `Box` is.
2. The paste deletes `Box` and inserts it again, so the remembered position is
   lost.
3. The parser read nothing, so `changed()` has nothing to list. The application
   never reads `Box` again, and it disappears from the outline.

A special rule for this case was tried. It was more code, and it listed more
than the parser had read. The operator chose to remove the shortcut instead.
Replacing all of a 100,000-unit JSON text with itself now takes about 1 ms, not
0.02 ms.

**It doesn't help every application.** Moving a remembered token takes about as
long as reading one. The list helps an application that keeps few tokens, such
as an outline, or does more work for each, such as drawing a chart. One that
keeps every token can as well read them all again.

### D2 — Each version keeps its own list

The list covers one step, from the version before to this one. That is why it is
a question to a snapshot, like `version()`, and not part of the result of
`apply`. `textify-yrs` offers it through its snapshot without new code.

- A new document lists all of its text. An application can fill an empty outline
  and update it in the same way.
- An application that skips a version has to read the whole text again, or keep
  track of the parts it missed.
