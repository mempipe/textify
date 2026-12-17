// Example host adapter. Applications select factories by info string. Guests
// are opened lazily and keep local UTF-16 ranges, independent of their host.
export function openFencedMarkdown(module, initial, factories=new Map()){
  const md=new WebAssembly.Instance(module).exports
  let text='',blocks=[]
  function apply(from,to,s){
    const p=md.prepare(s.length)
    const buf=new Uint16Array(md.memory.buffer,p,s.length)
    for(let i=0;i<s.length;i++)buf[i]=s.charCodeAt(i)
    if(md.apply(from,to)<0)throw RangeError('Invalid Markdown edit')
  }
  function discover(){
    const out=[],n=md.lines()
    let open
    for(let i=0;i<n;i++){
      if(md.kind(i)!==2)continue
      const start=md.start(i)
      if(open){
        open.to=start
        out.push(open)
        open=undefined
      }else{
        const from=i+1<n?md.start(i+1):text.length
        const language=text.slice(start+3,from).trim().split(/\s+/)[0]
        open={language,from,to:text.length,guest:null}
      }
    }
    if(open)out.push(open)
    return out.filter(x=>factories.has(x.language))
  }
  function ensure(b){return b.guest??=factories.get(b.language)(text.slice(b.from,b.to))}
  function edit({from,to,insert}){
    if(!Number.isInteger(from)||!Number.isInteger(to)||from<0||from>to||to>text.length||typeof insert!=='string')
      throw new RangeError('Invalid edit')
    const delta=insert.length-(to-from)
    apply(from,to,insert)
    text=text.slice(0,from)+insert+text.slice(to)
    // A host scan also covers aliases, renamed fences and new closing lines.
    // Reuse every guest whose full interval maps across this splice.
    const next=discover()
    const byStart=new Map(next.map(b=>[b.from,b]))
    for(const b of blocks){
      if(!b.guest)continue
      const inside=from>=b.from&&to<=b.to
      const before=to<=b.from&&!inside
      if(!inside&&!before&&from<b.to)continue
      const moved=byStart.get(b.from+(before?delta:0))
      if(!moved||moved.language!==b.language||moved.to!==b.to+(inside||before?delta:0))continue
      if(inside)b.guest.edit({from:from-b.from,to:to-b.from,insert})
      moved.guest=b.guest
    }
    blocks=next
  }
  function pathAt(pos){
    const b=blocks.find(b=>pos>=b.from&&pos<b.to)
    if(!b)return []
    return ensure(b).pathAt(pos-b.from).map(x=>({...x,from:x.from+b.from,to:x.to+b.from,language:b.language}))
  }
  function diagnostics(){
    return blocks.flatMap(b=>(ensure(b).diagnostics?.()??[]).map(d=>({...d,from:d.from+b.from,to:d.to+b.from,language:b.language})))
  }
  function regions(){return blocks.map(({language,from,to,guest})=>({language,from,to,stats:guest?.stats()}))}
  apply(0,0,initial)
  text=initial
  blocks=discover()
  return {edit,pathAt,diagnostics,regions}
}
