// Rust's names for the tokens of each language, and for its lines or groups, in
// the order of their numbers.
const markdown=[
  ['Text','Hashes','Eol','CodeFence','EndFence','Code','Dashes','QuoteMark','ListMark',
   'Indent','More','Underline','Delimiters','Cells','Rule','Indented','Info','Html',
   'EmphasisMark','StrikeMark','CodeMark','LinkMark','Url','Title','Label','Escape','Entity',
   'HardBreak','TaskMark','CellMark','Target','Fragment','NameMark','Name','Value'],
  ['Document','Branch','Heading','Paragraph','Code','Fence','Trivia','Delimiter','Quote',
   'List','OrderedList','Item','Text','SetextHeading','Underline','TableDelimiter','TableRow','Rule',
   'Indented','Html','HtmlBlock','Table','TableHeader','Cell','Definition','Emphasis','Strong',
   'Strikethrough','CodeSpan','Link','Image','Autolink','WikiLink','Embed',
   'Footnote','FootnoteReference','Hashtag','Mention','Extension']]
const mermaid=[
  ['Label','Id','Open','Close','Indent','Unknown','Comment','Literal','Fence','Eol','Dashes',
   'Name','Colon','Comma','Space','Tag','Start','End','Reference','Keyword','Value','Section','Separator',
   'MissingName','MissingColon','MissingId','MissingStart','MissingEnd','MissingTarget','MissingValue',
   'Unexpected','MissingClose','MissingLabel','MissingDelimiter','Header',
   'Participant','Note','Block','Arrow','Mark','MissingArrow','BlockEnd','Node'],
  ['Document','Branch','Item','Error','Trivia','Header','Delimiter','Section','Task','Directive',
   'Participant','Message','Note','Block','Nodes']]
const yaml=[
  ['Indent','Dash','Key','Colon','Space','Scalar','Quoted','Block','Text','Open','Close','Comma',
   'Comment','Marker','Unknown','Eol','Unexpected','Unquoted','WrongEscape','WrongIndent',
   'MissingQuote','MissingBracket','MissingColon'],
  ['Entry','Item','Value','Text','Marker','Trivia','Unknown']]
export const json=[
  ['LBrace','RBrace','LBracket','RBracket','Comma','Colon','Key','String','Number','True','False','Null',
   'Whitespace','Invalid','MissingKey','MissingValue','MissingColon','MissingComma','MissingBrace','MissingBracket'],
  ['Root','Object','Array','Member','Error']]
const tables=Object.entries({markdown,mermaid,yaml,json})
// The editor session numbers 128 tokens, then 128 lines or groups, for each.
export const isToken=n=>!(n&128)
const known=[]
export function kindOf(n){
  return known[n]??=name(n)
}
function name(n){
  const [language,names]=tables[n>>8]
  return Object.freeze({kind:names[n>>7&1][n&127],language})
}
