// Builds crates/tooling/textify-bench against a chosen engine. Timing and allocation
// counting are always separate builds.
import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {copyFileSync, mkdirSync, readFileSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'

export const root = fileURLToPath(new URL('..', import.meta.url))
export const work = join(process.env.CARGO_TARGET_DIR ?? join(root, 'target'), 'textify-bench')

// Run from the repository root, so that every engine gets the pinned compiler.
function cargo(args, wanted) {
  const messages = execFileSync('cargo', [
    'build', '--release', '--offline', '--target-dir', join(work, 'target'),
    '--message-format', 'json-render-diagnostics', ...args,
  ], {cwd: root, encoding: 'utf8', maxBuffer: 2 ** 26, stdio: ['ignore', 'pipe', 'inherit']})
  const found = messages.split('\n').filter(Boolean).map(line => JSON.parse(line))
    .filter(m => m.reason === 'compiler-artifact')
    .flatMap(wanted)
  assert.equal(found.length, 1, `Expected one artifact, got ${found.length}`)
  return found[0]
}

const wasm = crate => m =>
  m.target.name === crate ? m.filenames.filter(file => file.endsWith('.wasm')) : []

function profile() {
  const text = readFileSync(join(root, 'Cargo.toml'), 'utf8')
  const match = text.match(/^\[profile\.release\]\n(?:[^[\n].*\n)+/m)
  assert(match, 'Cargo.toml has no release profile')
  return match[0]
}

// The generated package has its own workspace, so the reference never enters
// the repository's manifests or lockfile.
export function buildEngine(name, {session, editor, v04}) {
  const dir = join(work, name)
  mkdirSync(dir, {recursive: true})
  const path = value => JSON.stringify(value)
  const source = file => path(join(root, 'crates/tooling/textify-bench/src', file))
  const manifest = join(dir, 'Cargo.toml')
  writeFileSync(manifest, `[workspace]
[package]
name = "textify-bench"
version = "0.0.0"
edition = "2024"
[lib]
path = ${source('lib.rs')}
crate-type = ["rlib", "cdylib"]
[[bin]]
name = "textify-bench"
path = ${source('main.rs')}
[features]
measure = []
reference = []
[dependencies]
textify-session = { path = ${path(session)} }
textify-editor = { path = ${path(editor)} }
${v04 ? `old = { package = "textify-session", path = ${path(join(v04, 'crates/session'))}, features = ["bench-no-exports"] }
older = { package = "textify-editor", path = ${path(join(v04, 'crates/editor'))} }
` : ''}${profile()}`)

  const build = heap => {
    const features = [heap && 'measure', v04 && 'reference'].filter(Boolean)
    const args = ['--manifest-path', manifest, '--features', features.join(',')]
    const out = {native: join(dir, heap ? 'heap' : 'time'), wasm: join(dir, heap ? 'heap.wasm' : 'time.wasm')}
    // Both variants share output paths. Copy each before the next build.
    copyFileSync(cargo([...args, '--bin', 'textify-bench'], m => m.executable ?? []), out.native)
    copyFileSync(cargo([...args, '--lib', '--target', 'wasm32-unknown-unknown'], wasm('textify_bench')), out.wasm)
    return out
  }
  return {time: build(false), heap: build(true)}
}

// The module behind the public JavaScript editor of an engine in the reference.
export function buildEditor(name, manifest) {
  const out = join(work, `${name}-editor.wasm`)
  copyFileSync(cargo([
    '--locked', '--manifest-path', manifest, '--package', 'textify-session',
    '--lib', '--target', 'wasm32-unknown-unknown',
  ], wasm('textify_session')), out)
  return out
}
