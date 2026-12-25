import {readFile} from 'node:fs/promises'
import assert from 'node:assert/strict'
const {instance}=await WebAssembly.instantiate(await readFile(process.argv[2]??new URL(import.meta.resolve('@mempipe/textify/syntax.wasm'))))
const w=instance.exports
function edit(from,to,text) {
  const ptr=w.prepare(text.length)
  const buf=new Uint16Array(w.memory.buffer,ptr,text.length)
  for(let i=0;i<text.length;i++) buf[i]=text.charCodeAt(i)
  return w.apply(from,to)
}
const fence=String.fromCharCode(96).repeat(3)
const md=['# 🛠️ Notes',fence+'mermaid','mindmap','  R','    s[Search]',fence,'After'].join('\r\n')
assert.equal(edit(0,0,md),7)
const kinds=()=>Array.from({length:w.lines()},(_,i)=>w.kind(i))
assert.deepEqual(kinds(),[1,2,3,4,4,2,6])
assert.equal(w.start(4),md.indexOf('    s'))
const p=md.indexOf('Search')
assert.equal(edit(p,p,'Hybrid '),1)
assert.equal(w.start(6),md.indexOf('After')+7)
const f=md.indexOf('mermaid')
assert.equal(edit(f,f+7,'text'),5)
assert.deepEqual(kinds(),[1,2,5,5,5,2,6])
assert.equal(edit(99,999,''),-1)
console.log('Wasm smoke test passed: Markdown, Mermaid guest, CRLF, UTF-16 offsets, local rename, fence invalidation')

import {openOutline} from '@mempipe/textify'
const wasmModule=await WebAssembly.compile(await readFile(process.argv[2]??new URL(import.meta.resolve('@mempipe/textify/syntax.wasm'))))
const source='mindmap\n  r((🌱))\n    s[Search]\n'
const outline=openOutline(wasmModule,source)
const other=openOutline(wasmModule,source)
const path=outline.pathAt(source.indexOf('Search'))
assert.deepEqual(path.map(n=>n.kind),['Label','Item','Branch','Branch','Document'])
assert.deepEqual(outline.pathAt(0).map(n=>n.kind),['HeaderText','Header','Document'])
assert.throws(()=>other.replacement(path[0],'Test'),/foreign/)
const splice=outline.replacement(path[0],'Hybrid search')
assert.equal(outline.edit(splice),source.length+7)
assert.throws(()=>outline.replacement(path[0],'Test'),/Stale/)
assert.equal(outline.stats().parsed,1)
assert.equal(other.stats().width,source.length)
assert.deepEqual(other.pathAt(source.length),[])
console.log('Wasm outline path, replacement, document isolation and stale occurrence checks passed')

const front='---\ntitle: Plan\n---\n'
const titled=openOutline(wasmModule,front+source)
const kindsAt=text=>titled.pathAt((front+source).indexOf(text)).map(n=>n.kind)
assert.deepEqual(kindsAt('---'),['Dashes','Delimiter','Document'])
assert.deepEqual(kindsAt('Plan'),['Yaml','Frontmatter','Document'])
assert.deepEqual(kindsAt('Search'),['Label','Item','Branch','Branch','Document'])
console.log('Wasm outline frontmatter paths passed')

const incomplete='mindmap\nroot\n  a[Docs\n  ::icon(fa)\n  :::red\n    b[API]'
const recovering=openOutline(wasmModule,incomplete)
const pathToChild=()=>recovering.pathAt(recovering.stats().width-2).map(n=>n.kind)
assert.deepEqual(pathToChild(),['Label','Item','Branch','Branch','Branch','Document'])
const end=incomplete.indexOf('Docs')+4
recovering.edit({from:end,to:end,insert:']'})
assert.equal(recovering.stats().parsed,1)
assert.deepEqual(pathToChild(),['Label','Item','Branch','Branch','Branch','Document'])
