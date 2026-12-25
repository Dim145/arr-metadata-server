/**
 * A work's releases and ratings, country by country, read for one reader.
 *
 * The country is the reader's: the one they picked on a work's page to see
 * where it is watched, else the one the server was told to answer them for
 * (`tmdb.watchRegion`, set on their key or changed on the server), else the
 * one the language they read in points to, else the one the server guessed
 * from its own. The same rules as the server's, kept beside the page that
 * reads them: `MediaItem::certification_in` and `days_in` in Rust.
 */

import { countryOf, type Lang } from './i18n'
import type { CountryRelease, MediaItem, Me, ReleaseKind } from './types'

/** Where the country a reader picked is kept, in this browser alone. */
export const REGION_KEY = 'ams.watchRegion'

/** A country code as releases are filed under it: two letters, upper case. */
export function countryCode(raw: string | undefined | null): string | undefined {
  const code = raw?.trim().toUpperCase()
  return code && /^[A-Z]{2}$/.test(code) ? code : undefined
}

/** The country the reader picked, if they did. */
export function pickedRegion(): string | undefined {
  try {
    return countryCode(localStorage.getItem(REGION_KEY))
  } catch {
    return undefined
  }
}

/**
 * The reader's country: picked, set for them on the server, their language's,
 * or the server's guess. A server left in English answers for the United
 * States without anybody having said so: whoever reads it in French is shown
 * France, rather than a country neither they nor its administrator chose.
 */
export function readerRegion(me: Me | undefined, lang: Lang, picked = pickedRegion(), tags?: readonly string[]): string {
  const served = countryCode(me?.region)
  return picked ?? (me?.regionChosen ? served : undefined) ?? countryOf(lang, tags) ?? served ?? 'US'
}

/** A country's name where the engine knows it; its code where it does not. */
export function countryName(code: string, locale: string): string {
  try {
    return new Intl.DisplayNames([locale], { type: 'region' }).of(code.toUpperCase()) ?? code
  } catch {
    return code
  }
}

/** Whose rating stands for a country's when it lists several: cinemas first. */
const RANK: (ReleaseKind | undefined)[] = ['theatrical', 'limited', undefined, 'premiere', 'digital', 'physical', 'tv']

function rank(kind: ReleaseKind | undefined): number {
  const at = RANK.indexOf(kind)
  return at === -1 ? RANK.length : at
}

/**
 * Earliest first, a release with no day after every dated one. Compared as
 * text, which a `YYYY-MM-DD` day sorts by: `localeCompare` put the `~` that
 * used to stand in for a missing day before the digits, not after them.
 */
function byDay(a: string | undefined, b: string | undefined): number {
  if (a === b) return 0
  if (a === undefined) return 1
  if (b === undefined) return -1
  return a < b ? -1 : 1
}

/** One country's releases, earliest first; a rating with no day after the dated ones. */
export function releasesIn(item: MediaItem, country: string): CountryRelease[] {
  return (item.releases ?? [])
    .filter((r) => r.country.toUpperCase() === country)
    .sort((a, b) => byDay(a.date, b.date) || rank(a.releaseType) - rank(b.releaseType))
}

/**
 * The rating the work carries in a country: its record's, when that is the
 * country's — a person may have locked it — else the first its releases
 * there give, the one for cinemas before the rest.
 */
export function certificationIn(item: MediaItem, country: string): string | undefined {
  if (countryCode(item.contentRatingCountry) === country && item.contentRating?.trim()) {
    return item.contentRating.trim()
  }
  const rated = releasesIn(item, country)
    .filter((r) => r.certification?.trim())
    .sort((a, b) => rank(a.releaseType) - rank(b.releaseType) || byDay(a.date, b.date))
  return rated[0]?.certification?.trim()
}

/** The first day it came out in a country in cinemas: a limited run is one, a festival is not. */
export function cinemaDayIn(item: MediaItem, country: string): string | undefined {
  return releasesIn(item, country).find(
    (r) => (r.releaseType === 'theatrical' || r.releaseType === 'limited') && r.date,
  )?.date
}

/** Every country the work has releases or a rating in, but one, by name. */
export function otherCountries(item: MediaItem, but: string, locale: string): string[] {
  const codes = new Set((item.releases ?? []).map((r) => r.country.toUpperCase()))
  codes.delete(but)
  return [...codes].sort((a, b) => countryName(a, locale).localeCompare(countryName(b, locale), locale))
}
