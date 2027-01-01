// Hashtags, mentions, and the mentions that a host makes extensions.
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
import test from 'node:test'
import {nameOf,openEditor,openVersions} from '@mempipe/textify'
const module=new WebAssembly.Module(readFileSync(new URL(import.meta.resolve('@mempipe/textify/editor.wasm'))))
const mentionExtensions=[['due'],['schedule','due date']]
// Each element that has a name: its kind, what its parts say, and its value.
function names(doc){
  const found=[]
  const walk=node=>{
    const say=kind=>node.children.filter(e=>e.kind===kind).map(e=>doc.slice(e.from,e.to))
    if(/^(?:Hashtag|Mention|Extension)$/.test(node.kind))found.push([node.kind,say('Name').map(nameOf),...say('Value')])
    else node.children?.forEach(walk)
  }
  walk(doc.tree())
  return found
}

test('only the names that a host gives are extensions',()=>{
  const text='@due(2027-01-08) @schedule/"due date"(x) @schedule/due\\ date(y) @"schedule/due date"(z) @due #due(1)'
  assert.deepEqual(names(openEditor(module,text,'markdown',{mentionExtensions})),[
    ['Extension',['due'],'2027-01-08'],['Extension',['schedule','due date'],'x'],['Extension',['schedule','due date'],'y'],
    ['Mention',['schedule/due date']],['Mention',['due']],['Hashtag',['due'],'1']])
  assert.deepEqual(names(openEditor(module,text,'markdown')),[
    ['Mention',['due']],['Mention',['schedule','due date']],['Mention',['schedule','due date']],
    ['Mention',['schedule/due date']],['Mention',['due']],['Hashtag',['due'],'1']])
})
test('every version keeps the extensions, and an edit can finish one',()=>{
  const open=openVersions(module,'a @du(x','markdown',{mentionExtensions})
  const known=open.apply([{from:5,to:5,insert:'e'}])
  const closed=known.apply([{from:8,to:8,insert:')'}])
  assert.deepEqual([open,known,closed].map(names),[
    [['Mention',['du']]],[['Extension',['due']]],[['Extension',['due'],'x']]])
  // Only a finished one has the last mark.
  assert.deepEqual([known,closed].map(d=>d.pathAt(7)[0].kind),['Text','Value'])
  assert.deepEqual(closed.pathAt(8).map(e=>e.kind),['NameMark','Extension','Paragraph','Document'])
})
test('names that no mention can have are refused',()=>{
  for(const wrong of ['due',['due'],[[]],[['']],[['a\nb']],[[1]],[['\ud800']],[['a',,'b']],[,['a']]])
    assert.throws(()=>openEditor(module,'','markdown',{mentionExtensions:wrong}),/Invalid/)
})
test('a name says the same in quotes and with backslashes',()=>{
  for(const [written,said] of [
    ['a-b_c','a-b_c'],['"Product Design"','Product Design'],['Product\\ Design','Product Design'],
    ['“Product Design”','Product Design'],['”Product Design”','Product Design'],['"The \\"Good\\" Parts"','The "Good" Parts'],
    ['AC\\/DC','AC/DC'],['"a\\\\b\\c (d)"','a\\b\\c (d)'],['a\\(𠮷\\)','a(𠮷)'],
  ])assert.equal(nameOf(written),said)
})
