import {defaultKeymap, history, historyKeymap} from '@codemirror/commands'
import {EditorState} from '@codemirror/state'
import {EditorView, keymap, lineNumbers} from '@codemirror/view'
import wasm from '@mempipe/textify/editor.wasm?url'
import {fileListHost, markdownEditor} from '@mempipe/textify-codemirror'
import '@mempipe/textify-codemirror/style.css'
import {markdown} from './markdown.mjs'
import sketch from './sketch.svg?url&no-inline'
import {textify} from './textify.mjs'

const docs = {
  live: `---
status: Draft
due: 2027-01-15
public: false
tags: [launch, plan]
summary: |
  What we do before the launch,
  and who does it.
links:
  chat: launch-plan
---

# Launch plan

Move the caret into **bold text**, a [link](https://example.com) or \`code\` to see its Markdown.

- [x] ~~Name it~~, see [[Names#Shortlist|the shortlist]]
- [ ] Write to <team@example.com>[^1]
  - Ask what they need
- [ ] Book the room with @ana for #work/"Launch party"(40) @due(2027-01-15)
- Go to [[#Dates]] or to a [[page that is missing]]

1. Press Enter here to go on with the list
2. Press it twice to end it

> A quote with a list:
>
> - One
> - Two

## Dates

| Task | Days | Owner |
| :--- | ---: | :---: |
| **Design** | 3 | [[Ana]] |
| Review | 12 | |

\`\`\`js
// The fences show when the caret is in here.
const ready = tasks.every(task => task.done)
\`\`\`

![A sketch of the plan](sketch.svg)

![[Names]]

An underlined heading
---

This has a [reference link][plan], <kbd>HTML</kbd>, and [brackets] that nothing defines.

[plan]: https://example.com/plan "The plan"

[^1]: Before the review.

    A footnote can have more than one paragraph.
`,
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
const files = fileListHost([
  {path: 'Names.md', text: 'Textify, Weave, Loom'},
  {path: 'Ana.md'},
])
const names = {mentionExtensions: [['due']]}
const live = markdownEditor(module, {
  ...names,
  host: {
    ...files,
    imageSource: url => url === 'sketch.svg' ? sketch : null,
    openWiki: target => console.log('Open the page', target),
    canOpenLink: url => url.startsWith('https:'),
    openLink: url => window.open(url, '_blank', 'noopener'),
  },
})
const open = language => EditorState.create({
  doc: docs[language],
  extensions: language === 'live' ? live.extensions : [
    lineNumbers(),
    history(),
    keymap.of([...defaultKeymap, ...historyKeymap]),
    language === 'markdown' ? markdown(module, names) : textify(module, language),
  ],
})
const get = id => document.querySelector(id)
const select = get('#language'), source = get('#source'), dark = get('#dark')
const view = new EditorView({state: open(select.value), parent: document.body})
const setDark = on => document.documentElement.classList.toggle('dark', on)
select.addEventListener('change', () => {
  view.setState(open(select.value))
  // Both boxes belong to Live Preview. The other languages here have light colors only.
  for (const box of [source, dark]) {
    box.checked = false
    box.disabled = select.value !== 'live'
  }
  setDark(false)
})
source.addEventListener('change', () => live.setMode(view, source.checked ? 'source' : 'live'))
dark.addEventListener('change', () => setDark(dark.checked))
