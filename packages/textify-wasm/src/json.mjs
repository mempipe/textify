// One independent UTF-16 JSON editing session per instance.
const tokens=['LBrace','RBrace','LBracket','RBracket','Comma','Colon','String','Number',
 'True','False','Null','Whitespace','Invalid','MissingKey','MissingValue','MissingColon',
 'MissingComma','MissingBrace','MissingBracket']
const nodes=['Root','Object','Array','Member','Fragment','Error']
const modes=['unchanged','subtree','siblings','full']
export function openJson(module,source){
  const w=new WebAssembly.Instance(module).exports
  function prepare(s){
    if(typeof s!=='string') throw new TypeError('Expected a string')
    const p=w.prepare(s.length)
    const view=new Uint16Array(w.memory.buffer,p,s.length)
    for(let i=0;i<s.length;i++)view[i]=s.charCodeAt(i)
  }
  prepare(source)
  let width=w.json_open(),version=0
  const occurrences=new WeakMap()
  function valid(p){return Number.isInteger(p)&&p>=0&&p<=width}
  function edit({from,to,insert}){
    if(!valid(from)||!valid(to)||from>to)throw new RangeError('Invalid UTF-16 range')
    prepare(insert)
    const n=w.json_edit(from,to)
    if(n===-1)throw new RangeError('Edit rejected')
    width=n;version++
    return width
  }
  function records(ptr,stride){
    const data=new Uint32Array(w.memory.buffer,ptr,w.dump_len())
    const out=[]
    for(let i=0;i<data.length;i+=stride){
      const k=data[i]
      const record={kind:k>=32?nodes[k-32]:tokens[k],from:data[i+1],to:data[i+2]}
      if(stride===4){record.index=data[i+3];occurrences.set(record,version)}
      out.push(Object.freeze(record))
    }
    return out
  }
  function pathAt(pos){
    if(!valid(pos))throw new RangeError('Invalid position')
    return records(w.json_path(pos),4)
  }
  function diagnostics(){return records(w.json_diagnostics(),3)}
  function replacement(target,insert){
    if(occurrences.get(target)!==version)throw new Error('Stale or foreign occurrence')
    return {from:target.from,to:target.to,insert}
  }
  function stats(){
    const s=w.json_stat
    return {version,width,errors:s(1),mode:modes[s(2)],submitted:s(3),attempts:s(4),
      ancestors:s(5),from:s(6),oldEnd:s(7),newEnd:s(8),recovered:Boolean(s(9))}
  }
  function text(){
    const p=w.json_source()
    const a=new Uint16Array(w.memory.buffer,p,width)
    let s=''
    for(let i=0;i<width;i+=8192)s+=String.fromCharCode(...a.subarray(i,i+8192))
    return s
  }
  return {edit,pathAt,replacement,diagnostics,stats,text}
}
