// Notes of about 100,000 units, and what is typed in them.
const many = (n, f) => Array.from({length: n}, (_, i) => f(i)).join('')
const words = 'The plan has **two parts** and [a link](https://example.com/a) for each of them, '
export const notes = {
  mixed: many(415, i => `## Part ${i}\n\n${words}\nwith a second line and \`code\` in it.\n\n- one *item* here\n- another\n  - and one inside\n\n> a quote with ${i} words\n\n| a | b |\n| - | - |\n| ${i} | c |\n\n`),
  list: many(1600, i => `${'  '.repeat(i % 4)}- item ${i} with **some** text in it and [more](u) of that\n`),
  wrapped: many(1200, i => `line ${i} of one paragraph with **bold** text and \`code\` in the middle of it\n`),
  oneLine: words.repeat(1230) + '\n',
  quote: many(650, i => `> paragraph ${i} with **bold** text and [a link](u) in it, long enough to matter\n> and its second line, which ends here, with a few more words than that\n>\n`),
  quotedCode: '> ```\n' + many(1700, i => `> code line ${i} which could be read as text with **bold** in it\n`) + '> ```\n',
}
const middle = (text, mark) => text.indexOf(mark, text.length >> 1) + mark.length
const typing = (text, mark) => ({text, at: middle(text, mark), keys: 'a word typed here, with **bold** in it and more '})
const removing = text => ({text, toggle: 0})
export const cases = {
  'type in a mixed note': typing(notes.mixed, 'with a second line'),
  'type in a long list': typing(notes.list, 'with '),
  'type in a paragraph of 1,200 lines': typing(notes.wrapped, 'one paragraph'),
  'type in a paragraph of one line': typing(notes.oneLine, 'The plan has '),
  'remove or add the first `>` of a long quote': removing(notes.quote),
  'the same, before a long fence in the quote': removing(notes.quotedCode),
}
/** Types the keys and deletes them again, or removes and adds the first unit. */
export function steps({at, keys, toggle}, count = 400) {
  const one = toggle === undefined
    ? [...keys].map((insert, i) => ({from: at + i, to: at + i, insert}))
        .concat([...keys].map((_, i) => ({from: at + keys.length - i - 1, to: at + keys.length - i, insert: ''})))
    : [{from: 0, to: 1, insert: ''}, {from: 0, to: 0, insert: '>'}]
  const all = []
  while (all.length < count) all.push(...one)
  return all
}
