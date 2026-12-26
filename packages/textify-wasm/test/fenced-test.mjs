import {openFencedMarkdown,openJson,openOutline} from '@mempipe/textify'
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
function load(name){return new WebAssembly.Module(readFileSync(new URL(import.meta.resolve(`@mempipe/textify/${name}.wasm`))))}
const host=load('lines'),json=load('json')
assert(!WebAssembly.Module.exports(host).some(e=>e.name.startsWith('json_')))
assert(!WebAssembly.Module.exports(json).some(e=>e.name==='apply'))
const src=['# 🪴','```json',`{"a":12,"b":"${'x'.repeat(64)}"}`,'```','```mermaid','mindmap','  R','```',''].join('\r\n')
const extensions=new Map([['json',s=>openJson(json,s)],['mermaid',s=>openOutline(host,s)]])
const d=openFencedMarkdown(host,src,extensions)
assert.equal(d.regions()[0].stats,undefined)
const p=src.indexOf('12')
assert.equal(d.pathAt(p)[0].from,p)
assert.equal(d.pathAt(src.indexOf('  R')+2)[0].kind,'Label')
d.edit({from:p,to:p+2,insert:''})
assert.deepEqual(d.diagnostics(),[{language:'json',kind:'MissingValue',from:p,to:p}])
assert.equal(d.regions()[0].stats.mode,'siblings')
d.edit({from:0,to:0,insert:'🦀\n'})
assert.equal(d.diagnostics()[0].from,p+3)
d.edit({from:p+3,to:p+3,insert:'3'})
assert.deepEqual(d.diagnostics(),[])
assert.equal(d.regions()[1].stats.version,0)
const q=src.indexOf('json')+3
d.edit({from:q,to:q+4,insert:'text'})
assert.deepEqual(d.regions().map(b=>b.language),['mermaid'])
const f=openFencedMarkdown(host,'```json\n{"x":',extensions)
assert(f.diagnostics().length>0)
f.edit({from:13,to:13,insert:'1}\n```'})
assert.deepEqual(f.diagnostics(),[])
// A fence in a quote or an item can end without a closing line.
for(const before of ['- ```\n  x\n\n','> ```\n\n','> ```mermaid\n> a\n\n','  ```\n  ```\n','- ```\n  ```\n']){
  const src=before+'```json\n{}\n```\n',from=src.indexOf('{')
  assert.deepEqual(openFencedMarkdown(host,src,extensions).regions(),[{language:'json',from,to:from+3,stats:undefined}])
}
console.log('Fenced JSON and Mermaid, lazy loading, repair, host positions and feature separation passed')
