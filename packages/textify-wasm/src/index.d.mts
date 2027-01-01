// Types for the editor API. See the README for what each part means.
export type EditorLanguage = 'plain' | 'mermaid' | 'markdown' | 'json'
export type Origin = 'local' | 'remote' | 'undo' | 'redo' | 'program'
export type Side = 'before' | 'after'

export interface Range {
  from: number
  to: number
}
export interface Change extends Range {
  insert: string
}
export interface Diagnostic extends Range {
  kind: string
}
export interface Syntax extends Range {
  kind: string
  language: 'markdown' | 'mermaid' | 'yaml' | 'json'
}
/** An element has children, and a token has none. */
export interface SyntaxNode extends Syntax {
  children?: SyntaxNode[]
}

/** What an editor and a version can both be asked. */
interface Queries {
  readonly length: number
  slice(from?: number, to?: number): string
  tokens(from?: number, to?: number): Syntax[] | null
  diagnostics(from?: number, to?: number): Diagnostic[] | null
  pathAt(position: number): Syntax[] | null
  tree(from?: number, to?: number): SyntaxNode | null
}
export interface Editor extends Queries {
  readonly version: number
  readonly lineCount: number
  readonly byteLength: number
  apply(
    changes: readonly Change[],
    options?: {base?: number; origin?: Origin},
  ): {version: number; length: number; origin: Origin}
  changed(): Range[]
  map(position: number, side?: Side): number
  mapBack(position: number, side?: Side): number
  selection(anchor: number, head: number): {anchor: number; head: number}
  lineStart(line: number): number
  lineCol(position: number): {line: number; column: number}
  offset(line: number, column: number): number
  toByte(position: number): number
  toUtf16(position: number): number
}
/** A text that never changes. `apply` gives a new one. */
export interface Version extends Queries {
  apply(changes: readonly Change[]): Version
}
export interface EditorOptions {
  storage?: 'shared' | 'owned'
  /**
   * The mentions that take a value in Markdown, as `@due(Friday)`. Each name is its parts, without
   * quotes and backslashes: `[['due'], ['schedule', 'due date']]`.
   */
  mentionExtensions?: readonly (readonly string[])[]
}
/** What the text of a `Name` token says, without its quotes and backslashes. */
export function nameOf(text: string): string
export function openEditor(
  module: WebAssembly.Module,
  text: string,
  language?: EditorLanguage,
  options?: EditorOptions,
): Editor
export function openVersions(
  module: WebAssembly.Module,
  text: string,
  language?: EditorLanguage,
  options?: EditorOptions,
): Version

export interface JsonSyntax extends Range {
  readonly kind: string
}
export interface JsonOccurrence extends JsonSyntax {
  readonly index: number
}
export interface Json {
  edit(change: Change): number
  pathAt(position: number): JsonOccurrence[]
  replacement(target: JsonOccurrence, insert: string): Change
  diagnostics(): JsonSyntax[]
  stats(): Record<string, unknown>
  text(): string
}
export function openJson(module: WebAssembly.Module, text: string): Json

export interface OutlineOccurrence extends Range {
  readonly kind: string
  readonly index: number
}
export interface Outline {
  pathAt(position: number): OutlineOccurrence[]
  edit(change: Change): number
  replacement(target: OutlineOccurrence, insert: string): Change
  stats(): Record<string, number>
}
export function openOutline(module: WebAssembly.Module, text: string): Outline
