// The editor session's answers about syntax, against the ones recorded for Rust.
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
import test from 'node:test'
import {openEditor,openJson} from '@mempipe/textify'
const load=name=>new WebAssembly.Module(readFileSync(new URL(import.meta.resolve(`@mempipe/textify/${name}.wasm`))))
const module=load('editor')
const samples=new URL('../../../crates/adapters/textify-session/tests/syntax/',import.meta.url)
const languages={'gantt.mmd':'mermaid','mindmap.mmd':'mermaid','frontmatter.mmd':'mermaid',
  'notes.md':'markdown','broken.json':'json','invalid.json':'json'}
const read=file=>readFileSync(new URL(file,samples),'utf8')
const name=e=>`${e.language}.${e.kind}`

test('the answers match Rust',()=>{
  for(const [file,language] of Object.entries(languages)){
    const doc=openEditor(module,read(file),language)
    const lines=doc.tokens().map(e=>{
      const path=e.from<e.to?doc.pathAt(e.from):[e]
      assert.deepEqual(path[0],e)
      return `${e.from}..${e.to} ${path.map(name).join(' < ')}`
    })
    const errors=doc.diagnostics()
    // An error is one of the tokens, without its language.
    const tokens=doc.tokens().map(({from,to,kind})=>({from,to,kind}))
    for(const e of errors)assert(tokens.some(t=>t.from===e.from&&t.to===e.to&&t.kind===e.kind))
    const named=errors.map(e=>`${e.from}..${e.to} ${language==='json'?'json':'mermaid'}.${e.kind}`)
    assert.equal([...lines,'errors',...named,''].join('\n'),read(file+'.txt'),file)
  }
})
test('a range holds what overlaps it, and the missing syntax at its ends',()=>{
  for(const [file,language] of Object.entries(languages)){
    const doc=openEditor(module,read(file),language)
    const within=(from,to)=>e=>e.from===e.to?from<=e.from&&e.to<=to:e.from<to&&from<e.to
    for(let from=0;from<=doc.length;from+=7)for(const to of [from,from+1,from+40,doc.length]){
      if(to>doc.length)continue
      assert.deepEqual(doc.tokens(from,to),doc.tokens().filter(within(from,to)))
      assert.deepEqual(doc.diagnostics(from,to),doc.diagnostics().filter(within(from,to)))
    }
    assert.deepEqual(doc.pathAt(doc.length),[])
    for(const ask of [()=>doc.tokens(2,1),()=>doc.diagnostics(0,doc.length+1),()=>doc.pathAt(-1)])
      assert.throws(ask,RangeError)
  }
})
test('plain text has no syntax',()=>{
  const plain=openEditor(module,'mindmap')
  for(const answer of [plain.pathAt(0),plain.tokens(),plain.diagnostics(0,3)])assert.equal(answer,null)
  const empty=openEditor(module,'','mermaid')
  for(const answer of [empty.pathAt(0),empty.tokens(),empty.diagnostics()])assert.deepEqual(answer,[])
})
test('a change from an older read is refused',()=>{
  const doc=openEditor(module,'mindmap\n  Docs\n  Demo\n','mermaid')
  const base=doc.version,[demo]=doc.pathAt(17)
  assert.deepEqual(demo,{from:17,to:21,kind:'Label',language:'mermaid'})
  doc.apply([{from:10,to:14,insert:'Guides'}],{base})
  assert.throws(()=>doc.apply([{...demo,insert:''}],{base}),/Stale/)
  assert.equal(doc.slice(),'mindmap\n  Guides\n  Demo\n')
})
test('both JSON openers name the same errors',()=>{
  const json=load('json')
  for(const [text,repair,...errors] of [
    ['{"x":}','{"x":1}',{from:5,to:5,kind:'MissingValue'}],
    ['[1','[1]',{from:2,to:2,kind:'MissingBracket'}],
    ['[@]','[]',{from:1,to:2,kind:'Invalid'}]]){
    const [a,b]=[openEditor(module,text,'json'),openJson(json,text)]
    assert.deepEqual(a.diagnostics(),errors)
    assert.deepEqual(b.diagnostics().map(e=>({...e})).map(({from,to,kind})=>({from,to,kind})),errors)
    a.apply([{from:0,to:text.length,insert:repair}]);b.edit({from:0,to:text.length,insert:repair})
    assert.deepEqual(a.diagnostics(),[]);assert.deepEqual(b.diagnostics(),[])
  }
})
test('reading the changed ranges is enough',()=>{
  const touches=r=>e=>e.from===e.to?r.from<=e.from&&e.to<=r.to:e.from<r.to&&r.from<e.to
  for(const [text,language,...steps] of [
    ['mindmap\n  Docs\n  Demo\n  Test\n','mermaid',
      [[[10,14,'Guides'],[24,28,'']],[[8,17],[24,27]]],
      [[[8,17,'']],[[8,8]]],
      [[[0,7,'gantt']],[[0,16]]]],
    ['# A\n```mermaid\nmindmap\n  B\n```\n','markdown',
      [[[25,26,'C']],[[23,27]]],
      [[[27,30,'']],[[27,28]]]],
    ['[1, "a", {"b": 2}]','json',
      [[[5,6,'c']],[[4,7]]],
      [[[1,2,'1']],[[1,2]]]]]){
    const doc=openEditor(module,text,language)
    assert.deepEqual(doc.changed(),[{from:0,to:text.length}])
    let kept=doc.tokens()
    for(const [edits,ranges] of steps){
      doc.apply(edits.map(([from,to,insert])=>({from,to,insert})))
      const changed=doc.changed()
      assert.deepEqual(changed.map(r=>[r.from,r.to]),ranges)
      kept=kept.map(e=>{
        const from=doc.map(e.from,'after')
        return {...e,from,to:e.from===e.to?from:doc.map(e.to,'before'),gone:e.from<e.to}
      }).filter(e=>!(e.gone&&e.from>=e.to)&&!changed.some(r=>touches(r)(e))).map(({gone,...e})=>e)
      for(const r of changed)kept.push(...doc.tokens(r.from,r.to))
      kept.sort((a,b)=>a.from-b.from||a.to-b.to)
      assert.deepEqual(kept,openEditor(module,doc.slice(),language).tokens())
    }
  }
  // An empty transaction isn't an edit, so both answers stay with the last one.
  const doc=openEditor(module,'mindmap\n  Docs\n  Demo\n','mermaid')
  doc.apply([{from:10,to:14,insert:'Guides'}])
  assert.deepEqual(doc.apply([]),{version:1,length:24,origin:'local'})
  assert.deepEqual([doc.changed(),doc.map(17)],[[{from:8,to:17}],19])
  const plain=openEditor(module,'mindmap')
  plain.apply([{from:0,to:1,insert:'x'}])
  assert.deepEqual(plain.changed(),[])
})
