// Immutable Rust snapshots, one mutable browser session per instance.
// Offsets refer to UTF-16 code units, like String.slice and CodeMirror.
import {kindOf,isToken} from './kinds.mjs'
const languages=['plain','mermaid','markdown','json']
const origins=['local','remote','undo','redo','program']
function index(p,max){
  if(!Number.isSafeInteger(p)||p<0||p>max)throw RangeError('Position out of range')
  return p
}
function checked(p){if(p===-1)throw RangeError('Invalid boundary or transaction');return p>>>0}
function copy(s,v,p=0){for(let i=0;i<s.length;i++)v[p+i]=s.charCodeAt(i)}
// Read each field once, before there are any views on Wasm memory. The copy is a
// plain array, even if the original isn't.
export function copyEdits(changes){
  if(!Array.isArray(changes))throw TypeError('Invalid transaction')
  return Array.from(changes,({from,to,insert})=>({from,to,insert}))
}
// What a `Name` says, without its quotes and backslashes. Rust's `name` does the same.
export const nameOf=text=>text.replace(/^["“”]([^]*)["”]$/,'$1').replace(/\\([ -/:-@[-`{-~])/g,'$1')
function copyNames(names){
  const valid=part=>typeof part==='string'&&part!==''&&!part.includes('\n')
  // A copy has no holes, which `every` would skip.
  const copied=Array.isArray(names)?Array.from(names,name=>Array.isArray(name)?Array.from(name):[]):[[]]
  if(!copied.every(name=>name.length&&name.every(valid)))throw TypeError('Invalid extensions')
  return copied.map(name=>name.join('\n')).join('\n\n')
}
export function openEditor(module,initial,language='plain',{storage='shared',mentionExtensions=[]}={}){
  if(!['shared','owned'].includes(storage))throw TypeError('Unknown storage mode')
  if(typeof initial!=='string'||!languages.includes(language))throw TypeError('Invalid editor options')
  const names=copyNames(mentionExtensions)
  const w=new WebAssembly.Instance(module).exports
  const input=n=>{const ptr=w.input(n);return new Uint16Array(w.memory.buffer,ptr,n)}
  if(names){copy(names,input(names.length));checked(w.extend())}
  copy(initial,input(initial.length))
  checked(w.open_editor(languages.indexOf(language),storage==='owned'))
  let length=initial.length,version=0,prior
  const query=(q,a=0,b=0)=>checked(w.query(q,a,b))
  function apply(changes,{base=version,origin='local'}={}){
    if(base!==version)throw Error('Stale transaction')
    if(!origins.includes(origin))throw TypeError('Invalid transaction')
    const edits=copyEdits(changes)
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
  function range(from=0,to=length){
    index(from,length);index(to,length)
    if(to<from)throw RangeError('Reversed range')
    return [from,to]
  }
  function syntax(what,from,to=from){
    const p=w.syntax(what,from,to)
    if(!p)return null
    const n=new Uint32Array(w.memory.buffer,p,1)[0]
    const v=new Uint32Array(w.memory.buffer,p+4,3*n)
    return Array.from({length:n},(_,i)=>({from:v[3*i],to:v[3*i+1],...kindOf(v[3*i+2])}))
  }
  function tree(from,to){
    const p=w.tree(...range(from,to))
    if(!p)return null
    const n=new Uint32Array(w.memory.buffer,p,1)[0]
    const v=new Uint32Array(w.memory.buffer,p+4,4*n)
    const open=[]
    for(let i=0;i<4*n;i+=4){
      // Spreading a kind here would take most of the time of this function.
      const {kind,language}=kindOf(v[i+2]),depth=v[i+3]
      const e={from:v[i],to:v[i+1],kind,language}
      if(!isToken(v[i+2]))e.children=[]
      if(depth)open[depth-1].children.push(e)
      open[depth]=e
    }
    return open[0]
  }
  function changed(){
    const p=w.changed()
    const n=new Uint32Array(w.memory.buffer,p,1)[0]
    const v=new Uint32Array(w.memory.buffer,p+4,2*n)
    return Array.from({length:n},(_,i)=>({from:v[2*i],to:v[2*i+1]}))
  }
  function slice(a,b){
    const [from,to]=range(a,b)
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
    // What to read again after the last edit. What doesn't touch these ranges is as
    // before, only moved, though what encloses it can differ. All of the text when
    // it was just opened.
    apply,changed,slice,map,mapBack:(p,side)=>map(p,side,true),
    selection(anchor,head){return {anchor:map(anchor,anchor<head?'before':'after'),head:map(head,head<anchor?'before':'after')}},
    lineStart:line=>query(2,index(line,length)),
    lineCol(p){const line=query(3,index(p,length));return {line,column:p-query(2,line)}},
    offset:(line,column)=>query(4,index(line,length),index(column,length)),
    toByte:p=>query(5,index(p,length)),toUtf16:p=>query(6,index(p,query(1))),
    // The token at a position and what encloses it, up to the document.
    pathAt:p=>syntax(0,index(p,length)),
    // These cover the whole text unless given a range. Missing syntax is
    // empty, and counts at either end. Null when the language has no syntax,
    // unlike an empty list.
    tokens:(from,to)=>syntax(1,...range(from,to)),
    diagnostics:(from,to)=>syntax(2,...range(from,to))?.map(({from,to,kind})=>({from,to,kind}))??null,
    // The document, with all lines, groups, tokens and what is inside a line, such
    // as a link. An element has its children, and a token has none. Given a range,
    // it has only what overlaps the range or touches it. Null when the language
    // has no syntax.
    tree,
    // An older version can be kept, and made the current one again. Edits to it
    // don't change the versions made from it before. See `openVersions`.
    keep:()=>({slot:w.keep(),length,version}),
    restore(kept){w.restore(kept.slot);({length,version}=kept);prior=undefined},
    release:slot=>w.release(slot)
  }
}
