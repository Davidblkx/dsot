// Puts dist/ into dist-bundle/dsot-web-v<version>.zip for `dsot web install`.
// The same files always give the same zip file.
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { join, relative, sep } from 'node:path'
import { fileURLToPath } from 'node:url'
import { zipSync } from 'fflate'

const root = fileURLToPath(new URL('..', import.meta.url))
const dist = join(root, 'dist')
const target = join(root, 'dist-bundle')
const { version } = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'))

const files = readdirSync(dist, { recursive: true, withFileTypes: true })
  .filter((entry) => entry.isFile())
  .map((entry) => join(entry.parentPath, entry.name))
  .map((path) => [relative(dist, path).split(sep).join('/'), readFileSync(path)])
  .sort(([a], [b]) => (a < b ? -1 : 1))
if (!files.some(([name]) => name === 'index.html')) throw new Error('dist/ has no index.html')

// Zip files store local time; its first year is the only one without surprises.
const zip = zipSync(Object.fromEntries(files), { level: 9, mtime: new Date(1980, 0, 1) })
const name = `dsot-web-v${version}.zip`
const sha256 = createHash('sha256').update(zip).digest('hex')
rmSync(target, { recursive: true, force: true })
mkdirSync(target)
writeFileSync(join(target, name), zip)
writeFileSync(join(target, `${name}.sha256`), `${sha256}  ${name}\n`)
console.log(`${join(target, name)}\n${sha256}`)
