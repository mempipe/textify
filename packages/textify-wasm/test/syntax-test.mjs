// The editor session's answers about syntax, against the ones recorded for Rust.
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
import test from 'node:test'
import {setFlagsFromString} from 'node:v8'
import {runInNewContext} from 'node:vm'
import {openVersions,openEditor,openJson,openOutline} from '@mempipe/textify'
const load=name=>new WebAssembly.Module(readFileSync(new URL(import.meta.resolve(`@mempipe/textify/${name}.wasm`))))
const module=load('editor')
const samples=new URL('../../../crates/adapters/textify-session/tests/syntax/',import.meta.url)
const languages={'gantt.mmd':'mermaid','mindmap.mmd':'mermaid','frontmatter.mmd':'mermaid','sequence.mmd':'mermaid',
  'mistakes.mmd':'mermaid','notes.md':'markdown','mistakes.md':'markdown','broken.json':'json','invalid.json':'json'}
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
    const tokens=doc.tokens()
    const named=errors.map(e=>{
      const token=tokens.find(t=>t.from===e.from&&t.to===e.to&&t.kind===e.kind)
      assert(token)
      return `${e.from}..${e.to} ${name(token)}`
    })
    assert.equal([...lines,'errors',...named,''].join('\n'),read(file+'.txt'),file)
    // The tree gives the same tokens, and what is around each. Two diagrams
    // never close something, and the error for that isn't in the tree.
    const walk=(e,around)=>{
      if(!e.children)return `${e.from}..${e.to} ${(e.from<e.to?[e,...around]:[e]).map(name).join(' < ')}`
      // A line or group is as wide as what is in it.
      assert.deepEqual([e.from,e.to],[e.children[0].from,e.children.at(-1).to])
      return e.children.flatMap(c=>walk(c,[e,...around]))
    }
    const open=['mindmap.mmd','frontmatter.mmd'].includes(file)
    assert.deepEqual(walk(doc.tree(),[]),open?lines.slice(0,-1):lines,file)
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
    for(const ask of [()=>doc.tokens(2,1),()=>doc.diagnostics(0,doc.length+1),()=>doc.pathAt(-1),()=>doc.tree(2,1)])
      assert.throws(ask,RangeError)
  }
})
test('plain text has no syntax',()=>{
  const plain=openEditor(module,'mindmap')
  for(const answer of [plain.pathAt(0),plain.tokens(),plain.diagnostics(0,3),plain.tree()])assert.equal(answer,null)
  const empty=openEditor(module,'','mermaid')
  for(const answer of [empty.pathAt(0),empty.tokens(),empty.diagnostics()])assert.deepEqual(answer,[])
  assert.deepEqual(empty.tree(),{from:0,to:0,kind:'Document',language:'mermaid',children:[]})
})
test('an outline follows from the tree alone',()=>{
  const outline=(text,language,read)=>{
    const doc=openEditor(module,text,language)
    const find=(e,kind)=>e.children.find(c=>c.kind===kind)
    const say=e=>e&&text.slice(e.from,e.to)
    return read(doc.tree(),find,say)
  }
  // A branch is a line, then what is inside it.
  assert.deepEqual(outline('mindmap\n  Plan\n    a[Docs]\n%% note\n\n      Guide\n    Demo\n','mermaid',(root,find,say)=>{
    const topics=e=>e.children.filter(c=>c.kind==='Branch')
      .map(b=>[say(find(b.children[0],'Label')),...topics(b)])
    return topics(root)
  }),[['Plan',['Docs',['Guide']],['Demo']]])
  assert.deepEqual(outline('gantt\n  Early :a, 1d\n  section Build\n  Design :b, 1d; Review :c, 1d\n\n  section Test\n  Try :d,\n','mermaid',(root,find,say)=>{
    const tasks=e=>e.children.filter(c=>c.kind==='Task')
      .flatMap(t=>t.children.filter(c=>c.kind==='Name').map(say))
    return [tasks(root),...root.children.filter(c=>c.kind==='Branch')
      .map(b=>[say(find(b.children[0],'Value')),...tasks(b)])]
  }),[['Early'],['Build','Design','Review'],['Test','Try']])
  assert.deepEqual(outline('sequenceDiagram\n  A->>B: x; B-->>A: y\n  alt ok\n    A-)B:\n  else no\n    loop z\n    end\n  end\n','mermaid',(root,find,say)=>{
    const part=e=>e.children.flatMap(c=>c.kind==='Message'
      ?c.children.filter(t=>['Reference','Arrow','Label'].includes(t.kind)).map(say)
      :c.kind==='Branch'?[[say(find(c.children[0],'Value')),...part(c)]]:[])
    return part(root)
  }),['A','->>','B','x','B','-->>','A','y',['ok','A','-)','B',['no',['z']]]])
  // Every node, and each link with its text and the subgraph it is in.
  assert.deepEqual(outline('flowchart LR\n  A[Start] --> B\n  subgraph s [Later]\n    B & C -->|yes| D\n  end\n','mermaid',(root,find,say)=>{
    const part=e=>e.children.flatMap(c=>c.kind==='Nodes'
      ?c.children.filter(t=>['Node','Arrow','Label'].includes(t.kind)).map(say)
      :c.kind==='Branch'?[[say(find(c.children[0],'Label')),...part(c)]]:[])
    return part(root)
  }),['A','Start','-->','B',['Later','B','C','-->','yes','D']])
  // A value, a colon and the last brace are missing.
  assert.deepEqual(outline('{"name": 1, "tags": ["a", {"id": }], "size" {}','json',(root,find,say)=>{
    const members=e=>e.children.flatMap(c=>c.kind==='Member'
      ?[[say(find(c,'Key')),...members(c)]]:c.children?members(c):[])
    return members(root)
  }),[['"name"'],['"tags"',['"id"']],['"size"']])
})
test('an outline and charts of a note follow from the tree alone',()=>{
  const text='Intro\n# Plan\n## Team\n```mermaid\nmindmap\n  root\n    Docs\n    Demo\n```\nAfter\n### Code\n```js\n# no\n\nx\n```\n## Dates\n```mermaid\ngantt\n  section Build\n  Design :a, 1d\n'
  const doc=openEditor(module,text,'markdown')
  const say=e=>text.slice(e.from,e.to)
  const find=(e,kind)=>e.children.find(c=>c.kind===kind)
  const read=e=>e.children.flatMap(c=>{
    if(c.kind==='Paragraph')return [say(find(c,'Text'))]
    if(c.kind==='Task')return [say(find(c,'Name'))]
    if(c.kind!=='Branch')return []
    const [first]=c.children
    const name=first.kind==='Heading'?find(first,'Text'):first.kind==='Item'?find(first,'Label'):
      first.kind==='Section'?find(first,'Value'):first
    return [[say(name).trim(),...read(c)]]
  })
  assert.deepEqual(read(doc.tree()),['Intro',['Plan',
    ['Team',['```mermaid',['root',['Docs'],['Demo']]],'After',['Code',['```js']]],
    ['Dates',['```mermaid',['Build','Design']]]]])
  // Docs, root, the fence, Team and Plan.
  assert.deepEqual(doc.pathAt(text.indexOf('Docs')).map(e=>e.kind),
    ['Label','Item','Branch','Branch','Branch','Branch','Branch','Document'])
  assert.deepEqual(doc.pathAt(text.indexOf('After')).map(e=>e.kind),
    ['Text','Paragraph','Branch','Branch','Document'])
})
test('a range of the tree is a part of the whole tree',()=>{
  const text='> a **b\n> c** [d](e)\n\nafter\n',doc=openEditor(module,text,'markdown')
  const show=e=>e.children?[e.kind,...e.children.map(show)]:e.kind
  assert.deepEqual(show(doc.tree(12,14)),['Document',['Quote',['Paragraph',
    ['Strong','EmphasisMark'],'Text',['Link','LinkMark']]]])
  assert.equal(doc.tree(12,14).children[0].to,21)
  for(const [file,language] of Object.entries(languages)){
    const doc=openEditor(module,read(file),language)
    const cut=(e,from,to)=>e.children?{...e,children:e.children.filter(c=>c.from<=to&&from<=c.to).map(c=>cut(c,from,to))}:e
    for(let from=0;from<=doc.length;from+=5)for(const to of [from,from+1,from+40]){
      if(to<=doc.length)assert.deepEqual(doc.tree(from,to),cut(doc.tree(),from,to))
    }
  }
})
test('a change from an older read is refused',()=>{
  const doc=openEditor(module,'mindmap\n  Docs\n  Demo\n','mermaid')
  const base=doc.version,[demo]=doc.pathAt(17)
  assert.deepEqual(demo,{from:17,to:21,kind:'Label',language:'mermaid'})
  doc.apply([{from:10,to:14,insert:'Guides'}],{base})
  assert.throws(()=>doc.apply([{...demo,insert:''}],{base}),/Stale/)
  assert.equal(doc.slice(),'mindmap\n  Guides\n  Demo\n')
})
test('an outline has the same names as the editor',()=>{
  const lines=load('lines')
  const token={Header:'HeaderText',Section:'SectionKeyword',Participant:'ParticipantKeyword',
    Note:'NoteKeyword',Block:'BlockKeyword'}
  for(const source of [
    '---\ntitle: Plan\n---\nmindmap\n  r((R))\n    s[S]:::x\n    ::icon(a)\n  a] b\n  %% note\n~~~\nliteral\n~~~\n',
    'gantt\n  title X\n  %%{init: {}}%%\n  section S\n  Task :crit, a1, after a0, 3d\n  T :2d; U :1d, x\n  weekday monday\n  accDescription C\n',
    'sequenceDiagram\n  participant A\n  alt x\n    A->>+B: y\n  else\n    A\n  end\n  Note over A: z\n',
    'flowchart LR\n  A[x]:::y -->|z| B & C\n  subgraph s [S]\n    A e1@-- t\n  end\n  class A,B c\n',
  ]){
    const doc=openEditor(module,source,'mermaid'),outline=openOutline(lines,source)
    for(let at=0;at<source.length;at++)
      assert.deepEqual(outline.pathAt(at).map(e=>e.kind),doc.pathAt(at).map(({kind,language},i)=>
        language==='yaml'?(i?'Frontmatter':'Yaml'):i?kind:token[kind]??kind),`${at}`)
  }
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
      // No new version, so the same ranges, but nothing moves again.
      [[],[[8,17],[24,27]]],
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
      const fresh=openEditor(module,doc.slice(),language)
      assert.deepEqual(kept,fresh.tokens())
      assert.deepEqual(doc.tree(),fresh.tree())
    }
  }
  const plain=openEditor(module,'mindmap')
  plain.apply([{from:0,to:1,insert:'x'}])
  assert.deepEqual(plain.changed(),[])
})
test('an older version can still be read and edited',()=>{
  const first=openVersions(module,'- a\n','markdown')
  const kinds=v=>v.tree().children.map(e=>e.kind)
  const second=first.apply([{from:0,to:2,insert:''}])
  const third=first.apply([{from:0,to:0,insert:'> '}])
  assert.deepEqual([first,second,third].map(kinds),[['List'],['Paragraph'],['Quote']])
  assert.deepEqual([first,second,third].map(v=>v.slice()),['- a\n','a\n','> - a\n'])
  assert.equal(second.apply([{from:0,to:0,insert:'- '}]).slice(),first.slice())
})
test('an edit can read another version while it is given',()=>{
  const first=openVersions(module,'cat','markdown')
  const bat=first.apply([{from:0,to:1,insert:'b'}])
  const rat=first.apply([{from:0,to:1,insert:'r'}])
  assert.equal(bat.apply([{from:2,to:3,get insert(){return rat.slice(2)}}]).slice(),'bat')
  class Edits extends Array{static get [Symbol.species](){rat.slice();return this}}
  assert.equal(bat.apply(Edits.of({from:2,to:3,insert:'d'})).slice(),'bad')
})
test('a method keeps its version',async()=>{
  setFlagsFromString('--expose-gc')
  const collect=runInNewContext('gc')
  let first=openVersions(module,'- a','markdown'),last=first.apply([{from:0,to:3,insert:'b'}])
  const {slice}=first
  first=undefined
  for(let i=0;i<5;i++){
    await new Promise(done=>setTimeout(done))
    collect()
    last=last.apply([{from:0,to:1,insert:'c'}])
  }
  assert.equal(slice(),'- a')
})
