import {openJson} from '@mempipe/textify'
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
const module=await WebAssembly.compile(readFileSync(new URL(import.meta.resolve('@mempipe/textify/syntax.wasm'))))
// The smaller modules have only their own languages.
const names=async name=>WebAssembly.Module.exports(await WebAssembly.compile(readFileSync(new URL(import.meta.resolve(`@mempipe/textify/${name}.wasm`))))).map(e=>e.name)
assert(!(await names('lines')).some(name=>name.startsWith('json_')))
assert(!(await names('json')).includes('open_outline'))
const start=`{"first":1,"next":[true,null],"text":"${'🔥'.repeat(32)}"}`
const d=openJson(module,start)
const [t]=d.pathAt(9)
assert.equal(t.kind,'Number')
d.edit(d.replacement(t,''))
assert.deepEqual(d.diagnostics(),[{kind:'MissingValue',from:9,to:9}])
assert.deepEqual(d.pathAt(18).map(x=>x.kind),['True','Array','Member','Object','Root'])
assert.throws(()=>d.replacement(t,'2'))
d.edit({from:9,to:9,insert:'1'})
assert.equal(d.stats().errors,0)
assert.equal(d.text(),start)
assert.equal(d.stats().mode,'siblings')
let seed=42
function random(n){seed=(Math.imul(seed,1664525)+1013904223)>>>0;return Math.floor(seed/4294967296*n)}
const tokens=['','0','1','e','[',']','{},','true','tru','\n','\r','\t',' ','\\','"',':',',','null','false','\ud800','🪴','"s"','+','-','.','{}','[1,2]','"a":2','{','}']
let count=0
for(let i=0;i<120;i++){
  let source=JSON.stringify({a:[true,1.34e-9,'X'],b:{c:i,d:[]},e:'a\\b',f:false},null,i%2?2:0)
  const doc=openJson(module,source)
  for(let j=0;j<100;j++){
    const from=random(source.length+1),to=from+random(Math.min(5,source.length+1-from))
    const insert=tokens[random(tokens.length)],old=source.slice(from,to)
    source=source.slice(0,from)+insert+source.slice(to)
    doc.edit({from,to,insert})
    let valid=true
    try{JSON.parse(source)}catch{valid=false}
    assert.equal(doc.stats().errors===0,valid,source)
    assert.equal(doc.text(),source)
    const ref=openJson(module,source)
    assert.deepEqual(doc.diagnostics(),ref.diagnostics(),source)
    if(source.length){
      const pos=random(source.length)
      assert.deepEqual(doc.pathAt(pos),ref.pathAt(pos),source)
    }
    if(!valid && random(4)!==0){
      doc.edit({from,to:from+insert.length,insert:old})
      source=source.slice(0,from)+old+source.slice(from+insert.length)
    }
    count++
  }
}
console.log('Wasm incremental JSON, fresh parses and JSON.parse validity checks passed',count)
