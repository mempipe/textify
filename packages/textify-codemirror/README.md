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
- **`scrollPastEnd`** lets the last line scroll to the top.
- **`history`** is the editor's own undo.
- **`mentionExtensions`** lists the mentions that take a value, such as `[['due']]` for `@due(Friday)`. The [main README](../../README.md#hashtags-and-mentions) says how they are read.

`editor` also has functions that change the view later:

- **`setMode(view, mode)`** switches between Live Preview and plain Markdown. The text, the selection, the undo history and the scroll position stay.
- **`refresh(view)`** asks your `host` again. Call it when an answer has changed.

The package also exports `insertNewlineContinueMarkup`, the command that Enter runs to continue a list or a quote. Bind it to another key where Enter does something else, such as sending a message.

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
- **To insert text with a button of your own**, call `view.focus()` first. While someone edits a cell or a property, the selection of the view is inside that table or frontmatter. The call moves it to the line below.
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

- **Colors:** `--tx-text`, `--tx-muted`, `--tx-faint`, `--tx-border`, `--tx-panel`, `--tx-accent`, `--tx-danger` and `--tx-selection`. `--tx-background` is behind menus, buttons on a table and what you edit. Set it if the page's color isn't the browser's own.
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

Another person's change leaves your caret, the Markdown that it shows, and the field or cell that you type in alone.

## What it shows

- **Formatted:** headings, emphasis, strikethrough, code, quotes, lists, links, images, wiki links, embeds and footnotes. A task has a checkbox that changes the text. A table is drawn, and [edited in its cells](#tables).
- **In color, as they are written:** hashtags, mentions and extensions. Their classes are `md-hashtag`, `md-mention` and `md-extension`.
- **As fields:** frontmatter, under the name [Properties](#properties).
- **As text:** HTML and the definitions of links.
- **`[text]` and `[^1]` are a link and a footnote only when the note defines them.** The [main README](../../README.md#markdown) says how Textify reads Markdown, and where it differs from CommonMark.

Enter continues a list, a task or a quote, and a second Enter ends it. Below the first item of a list, the second Enter leaves a blank line between the items instead, and a third ends it. Backspace removes the mark. An address pasted over selected text makes a link of it. The arrow keys reach hidden lines, such as the first line of a code block. Backspace just below a table, the form or a code block first goes into it, and so does Delete just above it.

## Tables

A click on a cell shows its Markdown, with the caret where you clicked if the two look the same. What you type changes only that cell. The rest of the table keeps its shape until you leave the cell.

The row and the column that you are in, or point at, each have a handle on the edge of the table. It opens a menu that inserts, moves and deletes, and the menu of a column also aligns it. Choosing the alignment that a column has takes it away. The plus signs add a row or a column at the end. "Edit as text" shows the table's Markdown.

| Key | What it does |
| --- | --- |
| Tab, Shift+Tab | The next or the previous cell. Tab in the last cell adds a row. |
| Enter | The cell below. In the last row it adds a row, and in an empty last row it goes on below the table. |
| Arrow keys | From the edge of a text to the next cell, and from the edge of the table to the note |
| Alt+Up, Alt+Down | Moves the row. On a Mac, Alt is Option. |
| Shift+F10 | The menu of the row. The right arrow goes on to the menu of the column. |
| Escape | The note, below the table |

- **A pipe in a cell is written as `\|`** for you. Pasted line breaks become spaces.
- **Pipes are never lined up again.** Only the cells that you change are written.
- **A click on a link edits its cell.** Hold Ctrl, or Command on a Mac, to open it. Without a keyboard, a link in a table can't be opened.
- **A table in a quote or a list, or one that is indented, is edited as text.**

## Properties

Frontmatter between two `---` lines at the top of a note is shown as a form. The YAML is the only copy: a field writes to it as you type, and changes only its own value. Comments, order, quotes and the style of a list stay.

The value decides the field:

| Value | Field |
| --- | --- |
| `Draft`, `12`, `"true"` | Text |
| `true`, `false` | A checkbox |
| `2027-01-15` | A date |
| `[a, b]`, or lines that start with `-` | Items. Enter or a comma adds one. |
| Lines below `\|` or `>` | Text of more than one line |
| Anything else, such as names inside a name | Its YAML. A click on it edits it as text. |

- **You type text, not YAML.** `a: b` gets the quotes that it needs. `true` or a date gets the field for it when you leave the text.
- **A click on a name opens its menu**, and so does Shift+F10 in its field. There you can rename or remove the property, and change its type.
- **Another type changes the value.** `Draft` as a list is `[Draft]`, and `true` as text is `"true"`. A text becomes a date when you pick a day. Undo brings the old value back.
- **An empty `tags` is a list.** Any other empty value is text.
- **"Edit as text", or a caret in the frontmatter, shows the YAML**, with colors for its keys, marks and comments. The form comes back when the caret leaves. It doesn't show comments.
- **The form is there only if the note has frontmatter.** Two `---` lines at the top are enough.

## Limits

- You can't select or paste more than one cell at a time, or drag rows and columns.
- Code in a fence has no colors, and a Mermaid diagram isn't drawn.
- Math isn't formatted.
- A property can't be moved in the form, only as text.
- **Not checked:** phones, tablets, Firefox, screen readers, and typing with an input method, as for Chinese or Japanese.

It works in a note of 5,000 lines: showing what a caret movement or a letter changes takes 3 to 7 ms at the median. That is the time in headless Chromium and WebKit on a Mac. A change reads the whole note's tree again, so a longer note takes longer.

## Development

```bash
moon run textify-codemirror:test
moon run textify-codemirror:typecheck
moon run textify-codemirror:bench
```

`bench` measures moving the caret and typing in a note of 5,000 lines, without a browser. Run it when the machine isn't busy.
