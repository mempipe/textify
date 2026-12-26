import {copyEdits,openEditor} from './editor.mjs'
// A document that never changes. `apply` gives a new one, and the old one can
// still be read and edited. For hosts whose own state works that way, such as
// CodeMirror's. A version's memory is freed once nothing refers to it.
export function openVersions(module,text,language,options){
  const editor=openEditor(module,text,language,options)
  const unused=new FinalizationRegistry(slot=>editor.release(slot))
  function version(){
    // Each method holds this, so one that is kept alone keeps the version too.
    const kept=editor.keep()
    unused.register(kept,kept.slot)
    const read=name=>(...args)=>{
      editor.restore(kept)
      return editor[name](...args)
    }
    const edit=read('apply')
    // Reading an edit can run code that reads another version, so it comes first.
    const apply=changes=>{edit(copyEdits(changes));return version()}
    return Object.freeze({length:kept.length,apply,
      slice:read('slice'),tokens:read('tokens'),tree:read('tree'),
      diagnostics:read('diagnostics'),pathAt:read('pathAt')})
  }
  return version()
}
