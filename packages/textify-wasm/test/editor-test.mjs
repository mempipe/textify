import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
import {openEditor} from '@mempipe/textify'
const module=new WebAssembly.Module(readFileSync(new URL(import.meta.resolve('@mempipe/textify/editor.wasm'))))
const sample=openEditor(module,'{"a":1,"b":2}','json')
sample.apply([{from:5,to:6,insert:''},{from:11,to:12,insert:'42'}],{origin:'remote'})
assert.equal(sample.slice(),'{"a":,"b":42}')
assert.equal(sample.diagnostics()[0].kind,'MissingValue')
assert.equal(sample.mapBack(5,'before'),5)
assert.equal(sample.mapBack(5,'after'),6)
sample.apply([{from:5,to:5,insert:'null'}])
assert.equal(sample.diagnostics().length,0)
assert.equal(sample.map(5,'before'),5)
assert.equal(sample.map(5,'after'),9)
assert.deepEqual(sample.selection(5,5),{anchor:9,head:9})
assert.deepEqual(sample.selection(5,2),{anchor:9,head:2})
assert.throws(()=>sample.apply([],{base:0}))
assert.throws(()=>sample.apply([{from:1,to:3,insert:''},{from:2,to:4,insert:''}]))
assert.throws(()=>sample.apply([{from:0,to:99,insert:''}]))
assert.equal(sample.version,2)
assert.equal(sample.slice(),'{"a":null,"b":42}')
{
 const chart='gantt\n  Design :a1, 2026-12-01,\n  weekday funday\n'
 const errors=[{from:31,to:31,kind:'MissingEnd'},{from:42,to:48,kind:'Unexpected'}]
 assert.deepEqual(openEditor(module,chart,'mermaid').diagnostics(),errors)
 const note='# Plan\n```mermaid\n'+chart+'```\n',at=note.indexOf(chart)
 const fenced=openEditor(module,note,'markdown')
 assert.deepEqual(fenced.diagnostics(),errors.map(e=>({...e,from:e.from+at,to:e.to+at})))
 fenced.apply([{from:at+31,to:at+31,insert:' 3d'},{from:at+48,to:at+48,insert:'x'}])
 assert.deepEqual(fenced.diagnostics(),[{from:at+45,to:at+52,kind:'Unexpected'}])
 assert.equal(openEditor(module,'a').diagnostics(),null)
 const every='gantt\n  :a1, 2026-12-01, 1d\n  Design\n  T :, 2026-12-01, 1d\n  T :a1, , 1d\n  T :a1, 2026-12-01,\n  T :a1, after , 1d\n  weekday\n  weekday funday\n'
 assert.deepEqual(openEditor(module,every,'mermaid').diagnostics(),[
  {from:8,to:8,kind:'MissingName'},{from:36,to:36,kind:'MissingColon'},{from:42,to:42,kind:'MissingId'},
  {from:68,to:68,kind:'MissingStart'},{from:93,to:93,kind:'MissingEnd'},{from:108,to:108,kind:'MissingTarget'},
  {from:123,to:123,kind:'MissingValue'},{from:134,to:140,kind:'Unexpected'}])
}
const same=openEditor(module,'ab')
same.apply([{from:1,to:1,insert:'A'},{from:1,to:1,insert:'B'}])
assert.equal(same.slice(),'aABb')
assert.equal(same.map(1,'before'),1)
assert.equal(same.map(1),3)
let seed=0x1c000
const random=n=>{seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed%n}
const pieces=['x','','','你','😀','\udc00','\ud800','\n','\r\n','e\u0301','\t','ÿ','🌏!']
function mapRef(pos,after,changes){
  let shift=0
  for(const {from,to,insert} of changes){
    if(pos<from)break
    if(pos===from && (from!==to||!after))break
    if(pos<to)return from+shift+(after?insert.length:0)
    shift+=insert.length-(to-from)
  }
  return pos+shift
}
let count=0
for(const language of ['plain','mermaid','markdown','json']){
 let src=language==='json'?'[1,2,3]':language==='mermaid'?'mindmap\n  root\n    aa\n':'a'.repeat(959)+'😀\r\n你好🌏\n'.repeat(120)
 const d=openEditor(module,src,language)
 for(let j=0;j<2500;j++){
  const n=src.length
  const edits=[]
  let end=0
  for(let k=0;k<1+j%4;k++){
   const from=end+random(n-end+1),to=from+random(Math.min(n-from,4)+1)
   const insert=pieces[random(pieces.length)]
   edits.push({from,to,insert})
   end=to
  }
  d.apply(edits,{base:d.version})
  let shift=0
  const inv=edits.map(({from,to,insert})=>{
    const start=from+shift
    shift+=insert.length-(to-from)
    return {from:start,to:start+insert.length,insert:src.slice(from,to)}
  })
  for(const {from,to,insert} of edits.toReversed())src=src.slice(0,from)+insert+src.slice(to)
  for(const side of ['before','after']){
    for(const p of [0,n,random(n+1),...edits.flatMap(x=>[x.from,x.to])])
      assert.equal(d.map(p,side),mapRef(p,side==='after',edits))
    for(const p of [0,src.length,random(src.length+1),...inv.flatMap(x=>[x.from,x.to])])
      assert.equal(d.mapBack(p,side),mapRef(p,side==='after',inv))
  }
  assert.equal(d.slice(),src)
  assert.equal(d.byteLength,Buffer.byteLength(src))
  assert.equal(d.lineCount,src.split('\n').length)
  const p=random(src.length+1)
  const prefix=src.slice(0,p)
  const line=prefix.split('\n').length-1,column=p-prefix.lastIndexOf('\n')-1
  assert.deepEqual(d.lineCol(p),{line,column})
  assert.equal(d.offset(line,column),p)
  const byte=Buffer.byteLength(prefix)
  if(byte+Buffer.byteLength(src.slice(p))!==d.byteLength){
   assert.throws(()=>d.toByte(p));assert.throws(()=>d.toUtf16(byte))
  }else{assert.equal(d.toByte(p),byte);assert.equal(d.toUtf16(byte),p)}
  count++
 }
}
console.log(count,'Wasm transactions validated across plain text, Mermaid, Markdown and JSON')
for(const language of ['markdown','mermaid','json']){
 const initial=language==='json'?JSON.stringify(Array.from({length:1500},(_,i)=>({name:'文本🙂',i}))):'a line\n🙂\r\n'.repeat(2000)
 const shared=openEditor(module,initial,language)
 const owned=openEditor(module,initial,language,{storage:'owned'})
 const changes=[{from:0,to:0,insert:' '},{from:4052,to:4053,insert:'你好🙌'}]
 for(const d of [shared,owned])d.apply(changes)
 assert.equal(shared.slice(),owned.slice())
 assert.equal(shared.lineCount,owned.lineCount)
 assert.equal(shared.byteLength,owned.byteLength)
 assert.deepEqual(shared.diagnostics(),owned.diagnostics())
 for(let p=0;p<shared.length;p+=211){
   assert.equal(shared.slice(p,Math.min(shared.length,p+4096)),owned.slice(p,Math.min(shared.length,p+4096)))
   assert.deepEqual(shared.lineCol(p),owned.lineCol(p))
 }
}
console.log('Wasm shared and owned ranges, Unicode offsets and diagnostics agree')
{
 const text='\uFEFF'+'x'.repeat(8190)+'🌎\uFEFF\ud800\n\udc00'+('y'.repeat(8192))+'\uFEFF'
 const e=openEditor(module,text,'markdown')
 for(const [a,b] of [[0,text.length],[8191,8192],[8192,8193],[8193,8194],[0,8193],[2,text.length-1],[0,0],[8194,text.length]]){
   assert.equal(e.slice(a,b),text.slice(a,b))
 }
 e.apply([{from:8190,to:8191,insert:'hi'}])
 assert.equal(e.slice(),text.slice(0,8190)+'hi'+text.slice(8191))
}
console.log('Wasm UTF-16 range boundaries, BOMs and isolated surrogate round trips passed')
for(const storage of ['shared','owned']){
 for(const [source,kind,at,repair] of [
  ['mindmap\n  a[🧪\r\n','MissingClose',14,']'],
  ['mindmap\n  a[]\n','MissingLabel',12,'x'],
  ['mindmap\n  a["x\n','MissingClose',15,'"]\n'],
  ['mindmap\n  ::icon(x\n','MissingClose',19,')\n'],
  ['---\ntitle: ok\n','MissingDelimiter',14,'---\n']
 ]){
  for(const language of ['mermaid','markdown']){
   const prefix=language==='markdown'?'```mermaid\n':''
   const text=prefix+source+(prefix?'```\n':'')
   const doc=openEditor(module,text,language,{storage})
   const from=prefix.length+at
   assert.deepEqual(doc.diagnostics(),[{kind,from,to:from}],source)
   doc.apply([{from,to:from,insert:repair}])
   assert.deepEqual(doc.diagnostics(),[])
  }
 }
}
