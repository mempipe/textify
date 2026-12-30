# textify-codemirror

A Markdown editor with Live Preview for [CodeMirror 6](https://codemirror.net). It hides the marks of a note's Markdown, and shows those of the element that the caret touches. The text itself never changes because of that. Textify is its only parser.

It isn't published yet. Use it from a checkout of this repository. To try it, run `moon run codemirror:start`.

## Use it

You create the editor's view, and the package gives you the extensions for it:

```js
import {EditorState} from '@codemirror/state'
import {EditorView} from '@codemirror/view'
import wasm from '@mempipe/textify/editor.wasm?url'
import {markdownEditor} from '@mempipe/textify-codemirror'
import '@mempipe/textify-codemirror/style.css'

const module = await WebAssembly.compileStreaming(fetch(wasm))
const editor = markdownEditor(module)
const view = new EditorView({
  state: EditorState.create({
    doc: '# Plan\n\nSome **bold** text',
    extensions: editor.extensions,
  }),
  parent: document.querySelector('#note'),
})
```

- **It needs a bundler that reads TypeScript**, such as Vite. `?url` is how Vite gives the address of a file.
- **Give the element around it a height.** The editor fills it, and scrolls. For an editor that is as high as its text, set `height: auto` on it and pass `scrollPastEnd: false`.
- **Add your own extensions beside these**, such as a placeholder or `EditorView.updateListener` to save the text.

These are the options, all optional:

- **`host`** connects it to your application. See [the next section](#connect-it-to-your-application).
- **`mode`** is `live`, or `source` to show plain Markdown.
- **`tables`** is `rendered`, or `source` to never draw a table.
- **`scrollPastEnd`** lets the last line scroll to the top.
- **`history`** is the editor's own undo.

`editor` also has functions that change the view later:

- **`setMode(view, mode)`** switches between Live Preview and plain Markdown. The text, the selection, the undo history and the scroll position stay.
- **`setTableMode(view, tables)`** does the same for tables.
- **`refresh(view)`** asks your `host` again. Call it when an answer has changed.

## Connect it to your application

A note doesn't know which pages exist, or where an image is. Your application says so through `host`:

```js
const editor = markdownEditor(module, {
  host: {
    resolveWiki: target => pages.has(target)
      ? {status: 'resolved', path: `${target}.md`}
      : {status: 'missing'},
    openWiki: (target, heading) => openPage(target, heading),
    imageSource: address => images.get(address) ?? null,
    canOpenLink: address => address.startsWith('https:'),
    openLink: address => window.open(address, '_blank', 'noopener'),
  },
})
```

- **Every method is optional.** Without `host` the editor works. An image then shows its Markdown, and every wiki link to a page looks missing.
- **The editor loads only the images that you return an address for.** So a note can't make it fetch something from the network by itself.
- **A click on a link opens it only if `canOpenLink` agrees.** Any other click puts the caret there. Hold Alt to put the caret in a link that opens.
- **Each method answers at once.** If you have to fetch the answer, return `{status: 'pending'}` from `resolveWiki`, and call `refresh` when you have it.
- **`mountEmbed`** draws what `![[Page]]` shows. Without it, a card shows the page's path.

[`host.ts`](src/host.ts) describes each method. `fileListHost` is a ready one with a fixed list of files, for a demo or a test.

## Change how it looks

The colors follow the page's `color-scheme`. Set it to `light dark` to follow the system. These properties change the rest, on the editor or on anything around it:

```css
#note {
  --tx-accent: rebeccapurple;
  --tx-font: Georgia, serif;
  --tx-width: 60ch;
}
```

- **Colors:** `--tx-text`, `--tx-muted`, `--tx-faint`, `--tx-border`, `--tx-panel`, `--tx-accent`, `--tx-danger` and `--tx-selection`.
- **Fonts:** `--tx-font` and `--tx-code-font`.
- **Space:** `--tx-width` is the widest that the text gets. `--tx-line-padding` is the space beside it.

## Share the text

When people edit a note together, undo should only undo your own changes. Pass `history: false`, and add the undo of what shares the text, such as [`y-codemirror.next`](https://github.com/yjs/y-codemirror.next):

```js
import {yCollab, yUndoManagerKeymap} from 'y-codemirror.next'

const text = shared.getText('note')
const extensions = [
  keymap.of(yUndoManagerKeymap),
  markdownEditor(module, {history: false}).extensions,
  yCollab(text, awareness),
]
```

Another person's change leaves your caret, and the Markdown that it shows, alone.

## What it shows

- **Formatted:** headings, emphasis, strikethrough, code, quotes, lists, links, images, wiki links, embeds and footnotes. A task has a checkbox that changes the text. A table is drawn when the caret is outside it.
- **As text:** HTML, the definitions of links, and frontmatter. Frontmatter has colors for its keys, marks and comments.
- **`[text]` and `[^1]` are a link and a footnote only when the note defines them.** The [main README](../../README.md#markdown) says how Textify reads Markdown, and where it differs from CommonMark.

Enter continues a list, a task or a quote, and a second Enter ends it. Below the first item of a list, the second Enter leaves a blank line between the items instead, and a third ends it. Backspace removes the mark. An address pasted over selected text makes a link of it. The arrow keys reach hidden lines, such as the first line of a code block.

## Limits

- You edit a table as Markdown, not in its cells. A click on a cell puts the caret there.
- Code in a fence has no colors, and a Mermaid diagram isn't drawn.
- Math isn't formatted.
- **Not checked:** phones, tablets, Firefox, screen readers, and typing with an input method, as for Chinese or Japanese.

It works in a note of 5,000 lines: showing what a caret movement or a letter changes takes 3 to 7 ms at the median. That is the time in headless Chromium and WebKit on a Mac. A change reads the whole note's tree again, so a longer note takes longer.

## Development

```bash
moon run textify-codemirror:test
moon run textify-codemirror:typecheck
moon run textify-codemirror:bench
```

`bench` measures moving the caret and typing in a note of 5,000 lines, without a browser. Run it when the machine isn't busy.
