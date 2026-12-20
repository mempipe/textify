// Immutable Rust snapshots, one mutable browser session per instance.
// Offsets refer to UTF-16 code units, like String.slice and CodeMirror.
const languages=['plain','mermaid','markdown','json']
const origins=['local','remote','undo','redo','program']
const json=['LBrace','RBrace','LBracket','RBracket','Comma','Colon','String','Number','True','False','Null','Whitespace','Invalid','MissingKey','MissingValue','MissingColon','MissingComma','MissingBrace','MissingBracket']
// Mermaid's token IDs. Markdown names an error in a fence or frontmatter as
// Mermaid does.
const mermaid=['Label','Id','Open','Close','Indent','Unknown','Comment','Literal','Fence','Eol','Dashes',
  'Name','Colon','Comma','Space','Tag','Start','End','Reference','Keyword','Value','Section','Separator',
  'MissingName','MissingColon','MissingId','MissingStart','MissingEnd','MissingTarget','MissingValue','Unexpected','MissingClose','MissingLabel','MissingDelimiter']
const issues={mermaid,markdown:mermaid,json}
function index(p,max){
  if(!Number.isSafeInteger(p)||p<0||p>max)throw RangeError('Position out of range')
  return p
}
function checked(p){if(p===-1)throw RangeError('Invalid boundary or transaction');return p>>>0}
function copy(s,v,p=0){for(let i=0;i<s.length;i++)v[p+i]=s.charCodeAt(i)}
export function openEditor(module,initial,language='plain',{storage='shared'}={}){
  if(!['shared','owned'].includes(storage))throw TypeError('Unknown storage mode')
  if(typeof initial!=='string'||!languages.includes(language))throw TypeError('Invalid editor options')
  const w=new WebAssembly.Instance(module).exports
  const input=n=>{const ptr=w.input(n);return new Uint16Array(w.memory.buffer,ptr,n)}
  copy(initial,input(initial.length))
  checked(w.open_editor(languages.indexOf(language),storage==='owned'))
  let length=initial.length,version=0,prior
  const query=(q,a=0,b=0)=>checked(w.query(q,a,b))
  function apply(changes,{base=version,origin='local'}={}){
    if(base!==version)throw Error('Stale transaction')
    if(!Array.isArray(changes)||!origins.includes(origin))throw TypeError('Invalid transaction')
    // Copy accessors before allocating any views on Wasm memory.
    const edits=changes.map(({from,to,insert})=>({from,to,insert}))
    let end=0,total=0
    for(const {from,to,insert} of edits){
      index(from,length);index(to,length)
      if(from<end||to<from||typeof insert!=='string')throw RangeError('Invalid or overlapping changes')
      end=to;total+=insert.length
    }
    if(base!==version)throw Error('Stale transaction')
    const hp=w.header(3*edits.length)
    const data=input(total)
    const h=new Uint32Array(w.memory.buffer,hp,3*edits.length)
    let i=0,p=0
    for(const {from,to,insert} of edits){
      h[i++]=from;h[i++]=to;h[i++]=insert.length
      copy(insert,data,p);p+=insert.length
    }
    const size=checked(w.commit(BigInt(version),origins.indexOf(origin)))
    prior=length;length=size
    if(edits.length)version++
    return {version,length,origin}
  }
  function map(p,side='after',back=false){
    if(prior===undefined)throw Error('No transaction')
    if(side!=='before'&&side!=='after')throw TypeError('Unknown affinity')
    return checked(w.mapped(index(p,back?length:prior),side==='after',back))
  }
  // Preserve BOM and isolated UTF-16 units even at a page or request edge.
  const decoder=typeof TextDecoder==='undefined'?null:new TextDecoder('utf-16le',{ignoreBOM:true,fatal:true})
  function decode(v){
    if(decoder){
      // A viewport may legitimately start or end inside a surrogate pair.
      const first=v[0],last=v[v.length-1]
      const a=first>=0xdc00&&first<=0xdfff?1:0
      const b=last>=0xd800&&last<=0xdbff?v.length-1:v.length
      try{
        if(!a&&b===v.length)return decoder.decode(v)
        return (a?String.fromCharCode(first):'')+decoder.decode(v.subarray(a,b))+
          (b<v.length?String.fromCharCode(last):'')
      }catch(e){if(!(e instanceof TypeError))throw e}
    }
    return String.fromCharCode(...v)
  }
  function slice(from=0,to=length){
    index(from,length);index(to,length)
    if(to<from)throw RangeError('Reversed range')
    let s=''
    for(let i=from;i<to;i+=8192){
      const end=Math.min(to,i+8192)
      const ptr=w.read_units(i,end)
      s+=decode(new Uint16Array(w.memory.buffer,ptr,end-i))
    }
    return s
  }
  return {
    get version(){return version},get length(){return length},get lineCount(){return query(0)},get byteLength(){return query(1)},
    apply,slice,map,mapBack:(p,side)=>map(p,side,true),
    selection(anchor,head){return {anchor:map(anchor,anchor<head?'before':'after'),head:map(head,head<anchor?'before':'after')}},
    lineStart:line=>query(2,index(line,length)),
    lineCol(p){const line=query(3,index(p,length));return {line,column:p-query(2,line)}},
    offset:(line,column)=>query(4,index(line,length),index(column,length)),
    toByte:p=>query(5,index(p,length)),toUtf16:p=>query(6,index(p,query(1))),
    // Null when the language reports no errors, unlike an empty list.
    diagnostics(){
      const names=issues[language]
      if(!names)return null
      const p=w.errors(),n=new Uint32Array(w.memory.buffer,p,1)[0]
      const v=new Uint32Array(w.memory.buffer,p+4,3*n)
      return Array.from({length:n},(_,i)=>({from:v[3*i],to:v[3*i+1],kind:names[v[3*i+2]]}))
    }
  }
}
