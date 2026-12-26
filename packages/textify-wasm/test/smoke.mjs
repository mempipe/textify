import {readFile} from 'node:fs/promises'
import assert from 'node:assert/strict'
import {openOutline} from '@mempipe/textify'
for(const name of ['syntax','lines']){
  const wasmModule=await WebAssembly.compile(await readFile(new URL(import.meta.resolve(`@mempipe/textify/${name}.wasm`))))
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
}
