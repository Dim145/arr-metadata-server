/**
 * What a first visit costs, held under a ceiling.
 *
 * The bundle grows a few words and a component at a time, and nobody sees it
 * happen: a visitor once downloaded every sentence of the administration to
 * read a film's page. This reads what `vite build` made and refuses a build
 * past the ceilings below, compressed as the server sends them.
 *
 *     npm run build && npm run sizes
 *
 * A ceiling is a decision, not a law of nature: raise one in the commit that
 * needs it, which says why. First look at what came in — words of the
 * administration belong in `lang/*.admin.ts`, a page of its own behind
 * `lazy` in `App.tsx`.
 */

import { readFileSync, readdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { gzipSync } from 'node:zlib'

const dist = fileURLToPath(new URL('../dist/', import.meta.url))
const page = readFileSync(`${dist}index.html`, 'utf8')
const assets = readdirSync(`${dist}assets`)

/** The one file of the page that a pattern finds in it. */
const linked = (pattern) => {
  const found = page.match(pattern)
  if (!found) throw new Error(`dist/index.html has nothing like ${pattern}`)
  return found[1]
}
/** A language's file, by the name its import gives it. */
const words = (name) => {
  const found = assets.filter((file) => new RegExp(`^${name.replace('.', '\\.')}-[\\w-]{8}\\.js$`).test(file))
  if (found.length !== 1) throw new Error(`${found.length} files in dist/assets are "${name}", where one was expected`)
  return `assets/${found[0]}`
}

/** Each file, and the most it may weigh, in kilobytes (1000 bytes) compressed. */
const ceilings = [
  ['the first script', linked(/<script[^>]+src="\/?(assets\/[^"]+\.js)"/), 190],
  ['the styles', linked(/<link[^>]+href="\/?(assets\/[^"]+\.css)"/), 28],
  ['the English words', words('en'), 20],
  ['the French words', words('fr'), 20],
]

let over = 0
for (const [what, file, ceiling] of ceilings) {
  const weight = gzipSync(readFileSync(dist + file), { level: 9 }).length / 1000
  const fits = weight <= ceiling
  if (!fits) over += 1
  console.log(`${fits ? 'ok  ' : 'OVER'} ${weight.toFixed(1).padStart(6)} kB of ${ceiling}  ${what} (${file})`)
  if (!fits && process.env.GITHUB_ACTIONS) {
    console.log(`::error file=frontend/scripts/sizes.mjs::${what} weigh ${weight.toFixed(1)} kB compressed, over the ${ceiling} kB a first visit is held to.`)
  }
}
process.exitCode = over ? 1 : 0
