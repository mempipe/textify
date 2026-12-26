// Builds the four WebAssembly modules from source into dist/.
import {execFileSync} from 'node:child_process'
import {copyFileSync, mkdirSync, rmSync} from 'node:fs'
import {fileURLToPath} from 'node:url'

const root = fileURLToPath(new URL('../../', import.meta.url))
const dist = fileURLToPath(new URL('./dist/', import.meta.url))

const modules = {
  editor: ['textify-session'],
  syntax: ['textify-adapter'],
  lines: ['textify-adapter', '--no-default-features', '--features', 'lines'],
  json: ['textify-adapter', '--no-default-features', '--features', 'json'],
}

// Cargo reports where it wrote the module, so this follows CARGO_TARGET_DIR
// and any other way of moving the target directory.
function build([crate, ...features]) {
  // The module type is asked for here and not in textify-session's manifest,
  // because Rust code links that crate too. Cargo turns off link-time
  // optimization for a crate that it builds as both.
  const messages = execFileSync('cargo', [
    'rustc', '--locked', '--lib', '--crate-type', 'cdylib', '--release', '--target', 'wasm32-unknown-unknown',
    '--message-format', 'json-render-diagnostics', '--package', crate, ...features,
  ], {cwd: root, encoding: 'utf8', maxBuffer: 2 ** 26, stdio: ['ignore', 'pipe', 'inherit']})
  const files = messages.split('\n').filter(Boolean).map(line => JSON.parse(line))
    .filter(m => m.reason === 'compiler-artifact' && m.target.name === crate.replaceAll('-', '_'))
    .flatMap(m => m.filenames)
    .filter(file => file.endsWith('.wasm'))
  if (files.length !== 1) throw new Error(`Expected one module from ${crate}, got ${files.length}`)
  return files[0]
}

rmSync(dist, {recursive: true, force: true})
mkdirSync(dist, {recursive: true})
for (const [name, args] of Object.entries(modules)) {
  // The adapter's variants share one output path. Copy each before the next
  // build replaces it.
  copyFileSync(build(args), `${dist}${name}.wasm`)
}
