// Finds and checks the 0.5.0 source archive, which holds the frozen 0.4 engine
// and the original paged 0.5 prototype. Nothing is ever written to it.
import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {createHash} from 'node:crypto'
import {existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync} from 'node:fs'
import {join, resolve} from 'node:path'

const archiveSum = '9d6ba0ea530a446e17d67a115dd6b8be9970aacfe88a74902b91c2106a7cf068'
export const sourceSum = 'f26a96ffa77f92a5741f4a18d87711a6342b1b85756c354c5f3840124896f7c6'

// The parts a comparison builds. The archive's own benchmarks, older engines
// and prebuilt modules aren't used.
const parts = ['Cargo.lock', 'Cargo.toml', 'bench/v04', 'crates', 'web/editor.mjs']

function files(root, path) {
  if (!statSync(join(root, path)).isDirectory()) return [path]
  return readdirSync(join(root, path))
    .filter(name => name !== 'target')
    .flatMap(name => files(root, `${path}/${name}`))
    .filter(name => /\.(rs|toml|lock|mjs)$/.test(name))
}

export function digest(root) {
  const hash = createHash('sha256')
  for (const path of parts.flatMap(part => files(root, part)).sort()) {
    const content = readFileSync(join(root, path))
    hash.update(`${path}\0${content.length}\0`).update(content)
  }
  return hash.digest('hex')
}

export function openReference(path, work) {
  let root = resolve(path)
  assert(existsSync(root), `No archive or directory at ${path}`)
  if (!statSync(root).isDirectory()) {
    const sum = createHash('sha256').update(readFileSync(root)).digest('hex')
    assert.equal(sum, archiveSum, `${path} isn't the 0.5.0 source archive`)
    const out = join(work, 'reference')
    rmSync(out, {recursive: true, force: true})
    mkdirSync(out, {recursive: true})
    const patterns = parts.map(part => `textify-pages/${part}${/\.\w+$/.test(part) ? '' : '/*'}`)
    execFileSync('unzip', ['-q', root, ...patterns, '-d', out])
    root = join(out, 'textify-pages')
  }
  for (const part of parts) assert(existsSync(join(root, part)), `${path} has no ${part}`)
  assert.equal(digest(root), sourceSum, `The sources in ${path} aren't the original ones`)
  return root
}
