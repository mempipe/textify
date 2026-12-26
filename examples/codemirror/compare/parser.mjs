import {GFM, parser as base} from '@lezer/markdown'
// What the prototype leaves out is turned off here too.
export const parser = base.configure([
  {defineNodes: GFM[0].defineNodes, parseBlock: GFM[0].parseBlock},
  {remove: ['HTMLBlock', 'LinkReference', 'HTMLTag', 'Autolink', 'Entity', 'HardBreak']},
])
