import {defaultKeymap, history, historyKeymap} from '@codemirror/commands'
import {EditorState} from '@codemirror/state'
import {EditorView, keymap, lineNumbers} from '@codemirror/view'
import wasm from '@mempipe/textify/editor.wasm?url'
import {markdown} from './markdown.mjs'
import {textify} from './textify.mjs'

const docs = {
  markdown: `Launch plan
===========

The plan has **two parts**, and [a link that
spans two lines](https://example.com) for *each of them*.

> - One line can open a quote, a list and an item.
>   This line stays in the item.
> - The next item has \`code\` in it.
lazy text is still in the quote

1. A fence in an item:

   \`\`\`mermaid
   mindmap
     root
       Docs
   \`\`\`
2. The next item

- [x] ~~Name it~~, see [the notes] or [[Names#Shortlist|the shortlist]]
- [ ] Write to <team@example.com>[^1]

This table is right below its text.
| Task | Days |
| --- | --- |
| **Design** | 3 |

[the notes]: https://example.com/notes "Notes"

[^1]: Before the review.

    A footnote can have more than one paragraph.
`,
  mermaid: `---
title: Launch plan
---
gantt
  dateFormat YYYY-MM-DD
  section Build
  Design :done, a1, 2026-12-01, 3d
  Review :a2, after a1,
  weekday funday
%% The two errors above are part of the example.
`,
  json: `{
  "title": "Launch plan",
  "public": false,
  "owner": null,
  "tasks": [
    {"id": "a1", "name": "Design", "days": 3, "done": true},
    {"id": "a2", "name": "Review" "days": 2, "done": flase}
  ],
  "note": "The two errors above are part of the example."
}
`,
}

const module = await WebAssembly.compileStreaming(fetch(wasm))
const open = language => EditorState.create({
  doc: docs[language],
  extensions: [
    lineNumbers(),
    history(),
    keymap.of([...defaultKeymap, ...historyKeymap]),
    language === 'markdown' ? markdown(module) : textify(module, language),
  ],
})
const select = document.querySelector('#language')
const view = new EditorView({state: open(select.value), parent: document.body})
select.addEventListener('change', () => view.setState(open(select.value)))
