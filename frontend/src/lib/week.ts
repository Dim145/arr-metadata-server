/**
 * The front page's week: one frame a work, however much of it airs.
 *
 * Two episodes the same evening were two frames side by side, and a daily
 * show five of the sixteen: a strip of what is on said the same thing over
 * and over. A work has one frame, on the first day of the week it is on,
 * saying what airs that day and how many episodes follow before the week is
 * out. The schedule, a link away, has them all.
 */

import { episodeCode } from './media'
import type { Airing, CalendarEntry } from './types'

export interface Frame {
  workId: string
  /** The reader's day it is stamped with: the first of the week. */
  day: string
  /** That day's episodes, in their order; none for a film coming out. */
  episodes: Airing['episode'][]
  /** What comes out, for a film. */
  release?: Extract<CalendarEntry, { kind: 'release' }>
  /** How many more episodes air later in the week. */
  later: number
}

/** The week's entries, each with the reader's day, made into a frame a work, in the order they come. */
export function framesOf(entries: { entry: CalendarEntry; day: string }[]): Frame[] {
  const frames = new Map<string, Frame>()
  for (const { entry, day } of entries) {
    const held = frames.get(entry.workId)
    if (entry.kind === 'release') {
      // A film has one day a release: the first says all of what comes out.
      if (!held) frames.set(entry.workId, { workId: entry.workId, day, episodes: [], release: entry, later: 0 })
      continue
    }
    if (!held) frames.set(entry.workId, { workId: entry.workId, day, episodes: [entry.episode], later: 0 })
    else if (held.day === day) held.episodes.push(entry.episode)
    else held.later += 1
  }
  for (const frame of frames.values()) {
    frame.episodes.sort((a, b) => a.seasonNumber - b.seasonNumber || a.episodeNumber - b.episodeNumber)
  }
  return [...frames.values()]
}

/**
 * Several episodes of an evening as one code: `S01E01–E02` where they follow
 * each other, `S01E01 + E05` where they do not, each in full across seasons.
 */
export function spanCode(episodes: Pick<Airing['episode'], 'seasonNumber' | 'episodeNumber'>[]): string {
  const [first] = episodes
  const last = episodes.at(-1)
  if (!first || !last) return ''
  if (episodes.length === 1) return episodeCode(first)
  const short = (n: number) => `E${String(n).padStart(2, '0')}`
  if (episodes.some((e) => e.seasonNumber !== first.seasonNumber)) return episodes.map(episodeCode).join(' + ')
  const running = episodes.every((e, index) => e.episodeNumber === first.episodeNumber + index)
  return running
    ? `${episodeCode(first)}–${short(last.episodeNumber)}`
    : [episodeCode(first), ...episodes.slice(1).map((e) => short(e.episodeNumber))].join(' + ')
}

/** The fewest posters that still read as a row: half of one, at its widest. */
export const HALF_A_ROW = 3

/**
 * A row's works without those already on the page: a work has its turn once.
 * Unless that leaves next to nothing, as it does in a catalogue of a dozen
 * works: the row is then given whole, a repeat being better than a hole.
 */
export function notYetShown<T extends { id: string }>(items: T[], above: ReadonlySet<string>): T[] {
  const fresh = items.filter((item) => !above.has(item.id))
  return fresh.length >= HALF_A_ROW ? fresh : items
}
