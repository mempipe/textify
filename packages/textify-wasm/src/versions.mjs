import {openEditor} from './editor.mjs'
// A document that never changes. `apply` gives a new one, and the old one can
// still be read and edited. For hosts whose own state works that way, such as
// CodeMirror's. A version's memory is freed once nothing refers to it.
export function openVersions(module,text,language,options){
  const editor=openEditor(module,text,language,options)
  const unused=new FinalizationRegistry(slot=>editor.release(slot))
  let current
  function version(){
    const kept=editor.keep()
    const read=name=>(...args)=>{
      if(current!==kept)editor.restore(kept)
      current=kept
      return editor[name](...args)
    }
    const edit=read('apply')
    const v={length:kept.length,apply(changes){edit(changes);return version()},
      slice:read('slice'),tokens:read('tokens'),nodes:read('nodes'),tree:read('tree'),
      diagnostics:read('diagnostics'),pathAt:read('pathAt')}
    unused.register(v,kept.slot)
    current=kept
    return Object.freeze(v)
  }
  return version()
}
