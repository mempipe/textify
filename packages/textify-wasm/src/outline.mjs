// One module instance per open outline. Pass a reusable WebAssembly.Module.
// Frontmatter has a `---` line (Delimiter, holding Dashes) around YAML lines
// (Frontmatter, holding Yaml tokens). Gantt lines and their tokens follow, then
// the tokens and lines of sequence diagrams, and those of flowcharts. A Rust token
// with the name of a line has another one here, such as `SectionKeyword` for `Section`.
const kinds = ['Document','Branch','Item','Error','Trivia','Header','Label','Id',
               'Open','Close','Indent','Unknown','Comment','Literal','Fence','Eol',
               'Dashes','Delimiter','Frontmatter','Yaml',
               'Section','Task','Directive',
               'Name','Colon','Comma','Space','Tag','Start','End','Reference','Keyword',
               'Value','SectionKeyword','Separator','MissingName','MissingColon',
               'MissingId','MissingStart','MissingEnd','MissingTarget','MissingValue',
               'Unexpected','MissingClose','MissingLabel','MissingDelimiter','HeaderText',
               'ParticipantKeyword','NoteKeyword','BlockKeyword','Arrow','Mark','MissingArrow','BlockEnd',
               'Participant','Message','Note','Block','Node','Nodes']
export function openOutline(module, source) {
  const w = new WebAssembly.Instance(module).exports
  function prepare(s) {
    if (typeof s !== 'string') throw new TypeError('Expected text')
    const p = w.prepare(s.length)
    const buffer = new Uint16Array(w.memory.buffer,p,s.length)
    for (let i=0; i<s.length; i++) buffer[i] = s.charCodeAt(i)
  }
  prepare(source)
  let width = w.open_outline()
  let version = 0
  const occurrences = new WeakMap()
  function valid(p) {
    return Number.isInteger(p) && p >= 0 && p <= width
  }
  function pathAt(pos) {
    if (!valid(pos)) throw new RangeError('Invalid position')
    const p = w.path_ptr(pos)
    const words = new Uint32Array(w.memory.buffer,p,w.dump_len())
    const path = []
    for (let i=0; i<words.length; i+=4) {
      const occurrence = Object.freeze({kind:kinds[words[i]], from:words[i+1],
                                        to:words[i+2], index:words[i+3]})
      occurrences.set(occurrence,version)
      path.push(occurrence)
    }
    return path
  }
  function edit({from,to,insert}) {
    if (!valid(from) || !valid(to) || from>to) throw new RangeError('Invalid edit')
    prepare(insert)
    const result = w.change(from,to)
    if (result === -1) throw new RangeError('Edit failed')
    width = result
    version++
    return width
  }
  function replacement(occurrence,insert) {
    if (occurrences.get(occurrence)!==version) throw new Error('Stale or foreign occurrence')
    return {from:occurrence.from,to:occurrence.to,insert}
  }
  function stats() {
    return {version,width,lines:w.outline_stat(1),
            parsed:w.outline_stat(2),suffix:w.outline_stat(3)}
  }
  return {pathAt,edit,replacement,stats}
}
