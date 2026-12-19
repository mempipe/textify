// Results are only comparable between runs if the workloads never change. The
// first six values come from the fixtures in the 0.5.0 archive.
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
import test from 'node:test'
import {fixture, gantts, names} from './fixtures.mjs'

const recorded = {
  'Mermaid': [166916, 'ee9e47b4cfbd2dc2daac707474efb72b7a3afbb39346704b64e00153dc3bf4c9'],
  'Markdown': [138900, 'a408de295aa8e42d3c7773380d72db8683de77bfacba78e2f89ca54b628665ab'],
  'JSON minified': [738891, 'caef27c6a7b723f8ae216e213f10447d96fac14e86b2b0488e7c54fd29c90c02'],
  'JSON pretty': [1438892, 'ce4817cc48c572abbcf988c598183fd87cd6b29e1c4ca3cbcd9adcef7534012d'],
  'Markdown Unicode': [161400, '87cf2bd4dfb1cbba32f3eb8d0001b72e705ceb5ba811bce05022f51c24a15106'],
  'JSON 10MB': [10638891, 'b8e20b742895c559966f8b1638a904105ec59460cc8d5f85fce3311e8231ae88'],
  'Gantt 100': [4331, '0aea2e35c111a138756d373518ea5af225581bfe4137203ffe6c7205dd1eb03a'],
  'Gantt 1,000': [45551, '0a3ca629cfca2bbccf79408beb16f6de46cd33e9e81b8d5474b1161f97aafc62'],
  'Gantt 10,000': [484751, 'a56a9bc46a9f9d69dc20647542fa911ee7e783654a2993ec04eea7e49dd7a489'],
}

test('every fixture has its recorded text, edit positions and edited text', () => {
  assert.deepEqual([...names, ...gantts], Object.keys(recorded))
  for (const name of Object.keys(recorded)) {
    const {src, middle, edits, expected} = fixture(name)
    const sum = createHash('sha256')
      .update(Buffer.from(src, 'utf16le'))
      .update(JSON.stringify([middle, edits]))
      .update(Buffer.from(expected, 'utf16le'))
      .digest('hex')
    assert.deepEqual([src.length, sum], recorded[name], name)
  }
})
